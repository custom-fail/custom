use std::sync::Arc;
use twilight_http::Client;
use twilight_model::gateway::event::Event;
use twilight_model::gateway::payload::incoming::GuildCreate;
use crate::context::Context;
use crate::models::config::automod::TriggerEvent;

pub mod automod;
mod case;
mod top;
mod cache;
mod restore;
mod setup;
mod interaction;

pub async fn on_event(
    event: Event,
    context: Arc<Context>,
    discord_http: Arc<Client>
) -> Result<(), ()> {
    match event {
        Event::MemberAdd(event) => {
            self::restore::mutes::run(event, discord_http, context).await.ok();
        }
        Event::BanRemove(event) => {
            self::restore::bans::run(event, &context.db).await.ok();
        }
        Event::MessageCreate(event) => {
            self::automod::run(event.message.to_owned(), discord_http, context.to_owned(), TriggerEvent::MessageCreate).await.ok();
            self::top::run(event.message, context).await.ok();
        }
        Event::MessageUpdate(event) => {
            self::automod::run(event.0, discord_http, context, TriggerEvent::MessageCreate).await.ok();
        }
        Event::GuildCreate(event) => {
            let guild = if let GuildCreate::Available(guild) = *event { guild } else { return Ok(()) };
            tokio::spawn(self::setup::run(guild.id, guild.joined_at, discord_http));
            self::cache::on_guild_create(&context.db, guild).await.ok();
        },
        Event::GuildUpdate(event) => {
            self::cache::on_guild_update(&context.db, discord_http, event).await.ok();
        },
        Event::GuildDelete(event) => {
            context.permissions.invalidate_guild(event.id);
            self::cache::delete_guild(&context.db, event.id).await.ok();
        },
        Event::CommandPermissionsUpdate(event) => {
            context.permissions.replace_command_permissions(event.0);
        },
        Event::RoleCreate(event) => {
            self::cache::on_role_upsert(&context.db, discord_http, event.guild_id, event.role).await.ok();
        },
        Event::RoleUpdate(event) => {
            self::cache::on_role_upsert(&context.db, discord_http, event.guild_id, event.role).await.ok();
        },
        Event::RoleDelete(event) => {
            self::cache::on_role_delete(&context.db, discord_http, event.guild_id, event.role_id).await.ok();
        },
        Event::ChannelCreate(event) => {
            if let Some(guild_id) = event.guild_id {
                self::cache::on_channel_upsert(&context.db, discord_http, guild_id, event.0).await.ok();
            }
        },
        Event::ChannelUpdate(event) => {
            if let Some(guild_id) = event.guild_id {
                self::cache::on_channel_upsert(&context.db, discord_http, guild_id, event.0).await.ok();
            }
        },
        Event::ChannelDelete(event) => {
            if let Some(guild_id) = event.guild_id {
                self::cache::on_channel_delete(&context.db, discord_http, guild_id, event.id).await.ok();
            }
        },
        Event::GuildAuditLogEntryCreate(event) => {
            self::case::run(event, discord_http, context).await.ok();
        }
        Event::InteractionCreate(interaction) => {
            self::interaction::run(interaction, discord_http, context).await.ok();
        }
        _ => return Err(()),
    };
    Ok(())
}
