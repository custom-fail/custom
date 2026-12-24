use crate::context::Context;
use crate::database::guilds::PartialGuild;
use crate::gateway::clients::DiscordClients;
use crate::models::config::GuildConfig;
use crate::ok_or_return;
use crate::server::guild::editing::{Change, GuildsEditing, PartialUser};
use crate::server::session::AuthorizationInformation;
use futures_util::{SinkExt, StreamExt};
use json_patch::Patch;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc::UnboundedSender;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tracing::{error, info};
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;
use twilight_model::user::CurrentUserGuild;
use warp::ws::{Message, WebSocket};

macro_rules! close {
    ($tx: expr, $reason: expr) => {
        let _ = $tx.send(OutboundAction::Close($reason));
    };
}

macro_rules! unwrap_or_close_and_return {
    ($target: expr, $tx: expr, $reason: expr) => {
        match $target {
            Ok(value) => value,
            Err(err) => {
                let reason = $reason;
                tracing::warn!(name: "connection closed due to error", ?err, ?reason);
                close!($tx, reason);
                return None
            }
        }
    };
}

#[derive(Debug)]
pub enum CloseReason {
    MessageIsNotString,
    CannotParseJSON,
}

impl CloseReason {
    pub fn code(&self) -> u16 {
        match self {
            CloseReason::MessageIsNotString => 4001,
            CloseReason::CannotParseJSON => 4002,
        }
    }

    pub fn text(&self) -> impl Into<Cow<'static, str>> {
        match self {
            CloseReason::MessageIsNotString => "Message is not UTF-8 string",
            CloseReason::CannotParseJSON => "Cannot parse JSON message",
        }
    }
}

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

pub struct Connection {
    pub user_id: Id<UserMarker>,
    pub session_id: u64,
    pub tx: UnboundedSender<OutboundAction>,
}

pub async fn handle_connection(
    context: Arc<Context>,
    discord_http: Arc<twilight_http::Client>,
    discord_clients: DiscordClients,
    ws: WebSocket,
    info: Arc<AuthorizationInformation>,
    guild: CurrentUserGuild,
    guilds_editing: Arc<GuildsEditing>,
) {
    let (mut ws_tx, mut ws_rx) = ws.split();

    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();

    let mut rx = UnboundedReceiverStream::new(rx);

    let session_id = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
    let guild_id = guild.id;

    let guilds_editing_clone = guilds_editing.clone();
    tokio::spawn(async move {
        let guilds_editing = guilds_editing_clone;
        while let Some(message) = rx.next().await {
            match message {
                OutboundAction::Message(msg) => {
                    if let Ok(data) = serde_json::to_string(&msg) {
                        let _ = ws_tx.send(Message::text(data)).await;
                    }
                }
                OutboundAction::Close(reason) => {
                    let _ = ws_tx
                        .send(Message::close_with(reason.code(), reason.text()))
                        .await;
                    guilds_editing.remove_connection(guild_id, session_id).await;
                    guilds_editing.broadcast_users(guild_id).await;
                }
            }
        }
        let _ = ws_tx.close().await;
    });

    guilds_editing
        .add_connection(
            guild_id,
            PartialUser::from(&info.user),
            Connection {
                user_id: info.user.id,
                session_id,
                tx: tx.to_owned(),
            },
        )
        .await;

    guilds_editing.broadcast_users(guild_id).await;

    if let Some((saved_config, changes, users, users_data)) = guilds_editing
        .get_initialization_data(&context, guild_id)
        .await
    {
        let cached = match context.db.get_guild(guild.id).await {
            Ok(Some(cached)) => cached,
            Ok(None) | Err(_) => {
                let guild_discord_http = saved_config
                    .application_id
                    .and_then(|id| discord_clients.get(&id).map(|c| c.value().clone()))
                    .unwrap_or_else(|| discord_http.clone());
                ok_or_return!(
                    context
                        .db
                        .fetch_and_set_guild(&guild_discord_http, guild.id)
                        .await,
                    Ok
                )
            }
        };

        let _ = tx.send(OutboundAction::Message(OutboundMessage::Initialization {
            cached,
            oauth2: guild.to_owned(),
            saved_config,
            changes,
            users,
            users_data,
            session_id,
        }));
    }

    while let Some(result) = ws_rx.next().await {
        let message = match result {
            Ok(message) => message,
            Err(error) => {
                error!(name: "error while receiving message on ws_rx channel", ?error);
                break;
            }
        };

        if !message.is_text() {
            let _ = tx.send(OutboundAction::Close(CloseReason::MessageIsNotString));
            break;
        }

        on_message(
            message,
            &info,
            &guild,
            &tx,
            &guilds_editing,
            &context,
            &discord_http,
            &discord_clients,
        )
        .await;
    }

    guilds_editing.remove_connection(guild_id, session_id).await;
    guilds_editing.broadcast_users(guild_id).await;
}
#[derive(Debug, Deserialize)]
#[serde(tag = "action", content = "data")]
enum InboundMessage {
    GuildConfigUpdate(Patch),
    SynchronizeCommands,
    ApplyChanges,
}

#[derive(Debug, Serialize)]
#[serde(tag = "action", content = "data")]
pub enum OutboundMessage {
    Initialization {
        oauth2: CurrentUserGuild,
        cached: PartialGuild,
        session_id: u64,
        saved_config: GuildConfig,
        changes: Vec<Change>,
        users: Vec<Id<UserMarker>>,
        users_data: HashMap<Id<UserMarker>, PartialUser>,
    },
    OverwriteConfigurationData {
        saved_config: GuildConfig,
        changes: Vec<Change>,
        is_synced: bool,
    },
    OverwriteUsers {
        users: Vec<Id<UserMarker>>,
        users_data: HashMap<Id<UserMarker>, PartialUser>,
    },
    OverwriteIsSynced(bool),
    PushChange(Change),
}

pub enum OutboundAction {
    Message(OutboundMessage),
    Close(CloseReason),
}

async fn on_message(
    message: Message,
    info: &Arc<AuthorizationInformation>,
    guild: &CurrentUserGuild,
    tx: &UnboundedSender<OutboundAction>,
    guilds_editing: &Arc<GuildsEditing>,
    context: &Arc<Context>,
    discord_http: &Arc<twilight_http::Client>,
    discord_clients: &DiscordClients,
) -> Option<()> {
    let message =
        unwrap_or_close_and_return!(message.to_str(), tx, CloseReason::MessageIsNotString);

    let message: InboundMessage = unwrap_or_close_and_return!(
        serde_json::from_str(message),
        tx,
        CloseReason::CannotParseJSON
    );

    match message {
        InboundMessage::GuildConfigUpdate(changes) => {
            guilds_editing
                .marge_changes(info.user.id, guild.id, changes.to_owned())
                .await?;
            guilds_editing
                .broadcast_change(guild.id, info.user.id, changes)
                .await?;
        }
        InboundMessage::ApplyChanges => {
            info!(
                name: "applying config changes",
                author_id = %info.user.id,
                guild_id = %guild.id
            );
            let is_synced = guilds_editing.apply_changes(&context, guild.id).await?;
            let _ = guilds_editing
                .broadcast_config_overwrite(&context, guild.id, is_synced)
                .await;
        }
        InboundMessage::SynchronizeCommands => {
            info!(
                name: "synchronizing commands",
                author_id = %info.user.id,
                guild_id = %guild.id
            );
            let config = guilds_editing
                .register_commands(&context, &discord_http, &discord_clients, guild.id)
                .await?;
            let _ = context
                .db
                .set_commands_as_synced(&config)
                .await
                .inspect_err(
                    |err| error!(name: "database error while updating commands bitfield", ?err),
                );
            let _ = tx.send(OutboundAction::Message(OutboundMessage::OverwriteIsSynced(
                true,
            )));
        }
    }

    Some(())
}
