use super::guild::GuildPermissions;
#[cfg(feature = "api")]
use super::guild::build_commands_map;
use crate::utils::errors::Error;
use dashmap::DashMap;
use std::sync::Arc;
use twilight_http::Client;
use twilight_http::error::ErrorType;
#[cfg(feature = "api")]
use twilight_model::application::command::Command;
use twilight_model::application::command::CommandType;
#[cfg(any(feature = "gateway", feature = "custom-clients"))]
use twilight_model::application::command::permissions::GuildCommandPermissions;
use twilight_model::application::interaction::Interaction;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker};

pub struct PermissionsCache {
    cache: DashMap<(Id<ApplicationMarker>, Id<GuildMarker>), Arc<GuildPermissions>>,
}

impl Default for PermissionsCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PermissionsCache {
    pub fn new() -> Self {
        Self {
            cache: DashMap::new(),
        }
    }

    /// Checks whether the interaction's member has permission to use at least one of the given commands or context menus.
    pub async fn can_use_any(
        &self,
        discord_http: &Client,
        interaction: &Interaction,
        commands: &[(CommandType, &str)],
    ) -> Result<bool, Error> {
        let guild_id = interaction
            .guild_id
            .ok_or("Missing guild_id in interaction")?;

        let guild_permissions = self
            .get_guild_command_permissions(discord_http, interaction.application_id, guild_id)
            .await?;

        guild_permissions.can_use_any_interaction(interaction, commands)
    }

    async fn get_guild_command_permissions(
        &self,
        discord_http: &Client,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
    ) -> Result<Arc<GuildPermissions>, Error> {
        if let Some(entry) = self.cache.get(&(application_id, guild_id)) {
            return Ok(Arc::clone(entry.value()));
        }

        self.fetch_guild_command_permissions(discord_http, application_id, guild_id)
            .await
    }

    async fn fetch_guild_command_permissions(
        &self,
        discord_http: &Client,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
    ) -> Result<Arc<GuildPermissions>, Error> {
        let interaction_client = discord_http.interaction(application_id);

        let commands_future = async {
            let response = interaction_client.guild_commands(guild_id).await?;
            response.models().await.map_err(Error::from)
        };

        let permissions_future = async {
            match interaction_client.guild_command_permissions(guild_id).await {
                Ok(response) => response.models().await.map_err(Error::from),
                Err(error) => match error.kind() {
                    ErrorType::Response { status, .. } if *status == 404 => Ok(Vec::new()),
                    _ => Err(Error::from(error)),
                },
            }
        };

        let (commands, permissions) = tokio::try_join!(commands_future, permissions_future)?;

        let guild_permissions = Arc::new(GuildPermissions::new(
            application_id,
            guild_id,
            commands,
            permissions,
        ));

        self.cache
            .insert((application_id, guild_id), Arc::clone(&guild_permissions));

        Ok(guild_permissions)
    }

    /// Updates cached permission overrides from `Event::CommandPermissionsUpdate`.
    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub fn replace_command_permissions(&self, updated: GuildCommandPermissions) {
        let key = (updated.application_id, updated.guild_id);
        if let Some(mut entry) = self.cache.get_mut(&key) {
            let mut guild_permissions = (**entry.value()).clone();
            if updated.id.get() == updated.application_id.get() {
                guild_permissions.application_permissions = if updated.permissions.is_empty() {
                    None
                } else {
                    Some(updated.permissions)
                };
            } else if updated.permissions.is_empty() {
                guild_permissions.command_permissions.remove(&updated.id);
            } else {
                guild_permissions
                    .command_permissions
                    .insert(updated.id, updated.permissions);
            }
            *entry.value_mut() = Arc::new(guild_permissions);
        }
    }

    /// Updates the cached command list after commands are synced on a guild.
    #[cfg(feature = "api")]
    pub fn set_guild_commands(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        commands: Vec<Command>,
    ) {
        if let Some(mut entry) = self.cache.get_mut(&(application_id, guild_id)) {
            let mut guild_permissions = (**entry.value()).clone();
            guild_permissions.commands = build_commands_map(commands);
            *entry.value_mut() = Arc::new(guild_permissions);
        }
    }

    #[cfg(feature = "api")]
    pub fn invalidate(&self, application_id: Id<ApplicationMarker>, guild_id: Id<GuildMarker>) {
        self.cache.remove(&(application_id, guild_id));
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub fn invalidate_guild(&self, guild_id: Id<GuildMarker>) {
        self.cache
            .retain(|(_, cached_guild_id), _| *cached_guild_id != guild_id);
    }
}
