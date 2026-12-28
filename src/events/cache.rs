use crate::database::Database;
use crate::database::guilds::{PartialChannel, PartialGuild, PartialRole};
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::channel::Channel;
use twilight_model::gateway::payload::incoming::GuildUpdate;
use twilight_model::guild::{Guild, Role};
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, RoleMarker};

pub async fn fetch_and_set(
    db: &Database,
    discord_http: Arc<Client>,
    guild_id: Id<GuildMarker>,
) -> Result<(), ()> {
    db.fetch_and_set_guild(&discord_http, guild_id)
        .await
        .map(|_| ())
        .map_err(|_| ())
}

pub async fn on_guild_create(db: &Database, event: Guild) -> Result<(), ()> {
    let mut partial = PartialGuild {
        name: event.name,
        icon: event.icon,
        roles: event.roles.into_iter().map(PartialRole::from).collect(),
        rules_channel_id: event.rules_channel_id,
        channels: event
            .channels
            .into_iter()
            .map(PartialChannel::from)
            .collect(),
    };
    partial.sort();
    set_guild(db, event.id, partial).await
}

pub async fn on_guild_update(
    db: &Database,
    discord_http: Arc<Client>,
    event: Box<GuildUpdate>,
) -> Result<(), ()> {
    let guild_id = event.0.id;
    let channels = match db.get_guild(guild_id).await {
        Ok(Some(existing)) => existing.channels,
        Ok(None) | Err(_) => return fetch_and_set(db, discord_http, guild_id).await,
    };

    let mut partial = PartialGuild {
        name: event.0.name,
        icon: event.0.icon,
        roles: event.0.roles.into_iter().map(PartialRole::from).collect(),
        rules_channel_id: event.0.rules_channel_id,
        channels,
    };
    partial.sort();
    set_guild(db, guild_id, partial).await
}

pub async fn on_role_upsert(
    db: &Database,
    discord_http: Arc<Client>,
    guild_id: Id<GuildMarker>,
    role: Role,
) -> Result<(), ()> {
    let Ok(Some(mut guild)) = db.get_guild(guild_id).await else {
        return fetch_and_set(db, discord_http, guild_id).await;
    };

    let partial_role = PartialRole::from(role);
    if let Some(existing) = guild.roles.iter_mut().find(|r| r.id == partial_role.id) {
        *existing = partial_role;
    } else {
        guild.roles.push(partial_role);
    }
    guild.sort();
    set_guild(db, guild_id, guild).await
}

pub async fn on_role_delete(
    db: &Database,
    discord_http: Arc<Client>,
    guild_id: Id<GuildMarker>,
    role_id: Id<RoleMarker>,
) -> Result<(), ()> {
    let Ok(Some(mut guild)) = db.get_guild(guild_id).await else {
        return fetch_and_set(db, discord_http, guild_id).await;
    };

    guild.roles.retain(|r| r.id != role_id);
    set_guild(db, guild_id, guild).await
}

pub async fn on_channel_upsert(
    db: &Database,
    discord_http: Arc<Client>,
    guild_id: Id<GuildMarker>,
    channel: Channel,
) -> Result<(), ()> {
    let Ok(Some(mut guild)) = db.get_guild(guild_id).await else {
        return fetch_and_set(db, discord_http, guild_id).await;
    };

    let partial_channel = PartialChannel::from(channel);
    if let Some(existing) = guild
        .channels
        .iter_mut()
        .find(|c| c.id == partial_channel.id)
    {
        *existing = partial_channel;
    } else {
        guild.channels.push(partial_channel);
    }
    guild.sort();
    set_guild(db, guild_id, guild).await
}

pub async fn on_channel_delete(
    db: &Database,
    discord_http: Arc<Client>,
    guild_id: Id<GuildMarker>,
    channel_id: Id<ChannelMarker>,
) -> Result<(), ()> {
    let Ok(Some(mut guild)) = db.get_guild(guild_id).await else {
        return fetch_and_set(db, discord_http, guild_id).await;
    };

    guild.channels.retain(|c| c.id != channel_id);
    set_guild(db, guild_id, guild).await
}

pub async fn set_guild(db: &Database, id: Id<GuildMarker>, guild: PartialGuild) -> Result<(), ()> {
    db.set_guild(id, guild).await.map_err(|_| ())
}

pub async fn delete_guild(db: &Database, id: Id<GuildMarker>) -> Result<(), ()> {
    db.delete_guild(id).await.map_err(|_| ())
}
