use crate::context::Context;
use crate::gateway::clients::DiscordClients;
use crate::models::config::GuildConfig;
use crate::server::guild::commands::get_guild_commands_list;
use crate::server::guild::ws::{Connection, OutboundAction, OutboundMessage};
use json_patch::Patch;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tracing::{error, warn};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};
use twilight_model::user::CurrentUser;
use twilight_model::util::ImageHash;

#[derive(Clone, Debug, Serialize)]
pub struct PartialUser {
    pub id: Id<UserMarker>,
    pub username: String,
    pub global_name: Option<String>,
    pub discriminator: u16,
    pub avatar: Option<ImageHash>,
}

impl From<&CurrentUser> for PartialUser {
    fn from(user: &CurrentUser) -> Self {
        Self {
            id: user.id,
            username: user.name.clone(),
            global_name: user.global_name.clone(),
            discriminator: user.discriminator,
            avatar: user.avatar,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub author_id: Id<UserMarker>,
    pub changes: Patch,
}

#[derive(Default)]
struct GuildEditingState {
    pub connections: Vec<Arc<Connection>>,
    pub changes: Vec<Change>,
    pub users_data: HashMap<Id<UserMarker>, PartialUser>,
}

impl GuildEditingState {
    fn unique_user_ids(&self) -> Vec<Id<UserMarker>> {
        let mut seen = HashSet::new();
        self.connections
            .iter()
            .map(|connection| connection.user_id)
            .filter(|user_id| seen.insert(*user_id))
            .collect()
    }

    fn prune_users_data(&mut self) {
        let mut active_ids: HashSet<Id<UserMarker>> = self
            .connections
            .iter()
            .map(|connection| connection.user_id)
            .collect();
        for change in &self.changes {
            active_ids.insert(change.author_id);
        }
        self.users_data.retain(|id, _| active_ids.contains(id));
    }
}

#[derive(Default)]
pub struct GuildsEditing(RwLock<HashMap<Id<GuildMarker>, Arc<Mutex<GuildEditingState>>>>);

impl GuildsEditing {
    pub async fn add_connection(
        &self,
        guild_id: Id<GuildMarker>,
        user: PartialUser,
        connection_data: Connection,
    ) {
        let guild = match self.get_guild(guild_id).await {
            Some(guild) => guild,
            None => {
                let guild = Arc::new(Mutex::new(GuildEditingState::default()));
                let mut lock = self.0.write().await;
                lock.insert(guild_id, guild.clone());
                drop(lock);
                guild
            }
        };

        let mut lock = guild.lock().await;
        lock.users_data.insert(user.id, user);
        lock.connections.push(Arc::new(connection_data));
    }

    pub async fn remove_connection(
        &self,
        guild_id: Id<GuildMarker>,
        session_id: u64,
    ) -> Option<()> {
        let guild = self.get_guild(guild_id).await?;
        let mut lock = guild.lock().await;
        lock.connections
            .retain(|connection| connection.session_id != session_id);
        lock.prune_users_data();
        Some(())
    }

    pub async fn marge_changes(
        &self,
        author_id: Id<UserMarker>,
        guild_id: Id<GuildMarker>,
        changes: Patch,
    ) -> Option<()> {
        let guild = self.get_guild(guild_id).await?;
        let mut guild_lock = guild.lock().await;
        guild_lock.changes.push(Change { author_id, changes });
        Some(())
    }

    async fn get_guild(&self, guild_id: Id<GuildMarker>) -> Option<Arc<Mutex<GuildEditingState>>> {
        let list_lock = self.0.read().await;
        list_lock.get(&guild_id).cloned()
    }

    pub async fn broadcast_users(&self, guild_id: Id<GuildMarker>) -> Option<()> {
        let guild = self.get_guild(guild_id).await?;
        let guild_lock = guild.lock().await;

        let users = guild_lock.unique_user_ids();
        let users_data = guild_lock.users_data.clone();

        for connection in &guild_lock.connections {
            let _ = connection
                .tx
                .send(OutboundAction::Message(OutboundMessage::OverwriteUsers {
                    users: users.clone(),
                    users_data: users_data.clone(),
                }));
        }

        Some(())
    }

    pub async fn broadcast_change(
        &self,
        guild_id: Id<GuildMarker>,
        author_id: Id<UserMarker>,
        changes: Patch,
    ) -> Option<()> {
        let guild = self.get_guild(guild_id).await?;
        let guild_lock = guild.lock().await;

        for connection in &guild_lock.connections {
            let _ = connection
                .tx
                .send(OutboundAction::Message(OutboundMessage::PushChange(
                    Change {
                        author_id,
                        changes: changes.to_owned(),
                    },
                )));
        }

        Some(())
    }

    pub async fn get_initialization_data(
        &self,
        context: &Arc<Context>,
        guild_id: Id<GuildMarker>,
    ) -> Option<(
        GuildConfig,
        Vec<Change>,
        Vec<Id<UserMarker>>,
        HashMap<Id<UserMarker>, PartialUser>,
    )> {
        let config = context
            .db
            .get_config(guild_id)
            .await
            .inspect_err(|error| error!(name: "database error", ?error))
            .ok()?;

        let guild = self.get_guild(guild_id).await?;
        let guild_lock = guild.lock().await;
        let users = guild_lock.unique_user_ids();

        Some((
            config.to_owned(),
            guild_lock.changes.to_owned(),
            users,
            guild_lock.users_data.clone(),
        ))
    }

    pub async fn broadcast_config_overwrite(
        &self,
        context: &Arc<Context>,
        guild_id: Id<GuildMarker>,
        is_synced: bool,
    ) -> Option<()> {
        let config = context
            .db
            .get_config(guild_id)
            .await
            .inspect_err(|error| error!(name: "database error", ?error))
            .ok()?;

        let guild = self.get_guild(guild_id).await?;
        let guild_lock = guild.lock().await;

        for connection in &guild_lock.connections {
            let _ = connection.tx.send(OutboundAction::Message(
                OutboundMessage::OverwriteConfigurationData {
                    saved_config: config.to_owned(),
                    changes: guild_lock.changes.to_owned(),
                    is_synced,
                },
            ));
        }

        Some(())
    }

    pub async fn apply_changes(
        &self,
        context: &Arc<Context>,
        guild_id: Id<GuildMarker>,
    ) -> Option<bool> {
        let config = context
            .db
            .get_config(guild_id)
            .await
            .inspect_err(|error| error!(name: "database error", ?error))
            .ok()?;

        let is_guild_premium = config.premium;

        let guild = self.get_guild(guild_id).await?;
        let mut guild_lock = guild.lock().await;

        let mut new_config = serde_json::to_value(config)
            .inspect_err(|error| error!(name: "cannot convert guild config to value", ?error))
            .ok()?;
        for patch in &guild_lock.changes {
            json_patch::patch(&mut new_config, &patch.changes)
                .inspect_err(
                    |error| error!(name: "error applying patch to guild config", ?patch, ?error),
                )
                .ok()?;
        }

        let new_config: GuildConfig = serde_json::from_value(new_config)
            .inspect_err(
                |error| error!(name: "cannot serialize config after applying patches", ?error),
            )
            .ok()?;

        if new_config.guild_id != guild_id {
            warn!(name: "someone tried changing guild_id in guild config", %guild_id);
            return None;
        }

        if new_config.premium != is_guild_premium {
            warn!(name: "someone tried changing premium in guild config", %guild_id);
            return None;
        }

        let is_synced = context
            .db
            .are_commands_synced(&new_config)
            .await
            .inspect_err(|error| error!(name: "database error", ?error))
            .unwrap_or_else(|_| true);

        context
            .db
            .save_config(guild_id, new_config)
            .await
            .inspect_err(|error| error!(name: "database error", ?error))
            .ok()?;

        guild_lock.changes = vec![];
        guild_lock.prune_users_data();

        Some(is_synced)
    }

    pub async fn register_commands(
        &self,
        context: &Arc<Context>,
        discord_http: &Arc<twilight_http::Client>,
        discord_clients: &DiscordClients,
        guild_id: Id<GuildMarker>,
    ) -> Option<GuildConfig> {
        let config = context
            .db
            .get_config(guild_id)
            .await
            .inspect_err(|error| error!(name: "database error", ?error))
            .ok()?;

        let guild_discord_http = config
            .application_id
            .and_then(|id| {
                discord_clients
                    .get(&id)
                    .map(|option| option.value().clone())
            })
            .unwrap_or_else(|| discord_http.clone());
        let application_id = config
            .application_id
            .unwrap_or_else(|| context.application_id);

        let commands = get_guild_commands_list(&config);
        let set_commands = async {
            guild_discord_http
                .interaction(application_id)
                .set_guild_commands(guild_id, &commands)
                .await
                .inspect_err(|error| {
                    error!(name: "error setting guild commands", ?error, %guild_id, %application_id)
                })
                .ok()
        };

        #[cfg(any(
            feature = "gateway",
            feature = "custom-clients",
            feature = "http-interactions"
        ))]
        match set_commands.await?.models().await {
            Ok(registered) => {
                context
                    .permissions
                    .set_guild_commands(application_id, guild_id, registered);
            }
            Err(_) => {
                context.permissions.invalidate(application_id, guild_id);
            }
        }

        #[cfg(not(any(
            feature = "gateway",
            feature = "custom-clients",
            feature = "http-interactions"
        )))]
        set_commands.await?;

        Some(config)
    }
}
