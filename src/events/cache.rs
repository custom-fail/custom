use std::sync::Arc;
use twilight_http::Client;
use twilight_model::gateway::payload::incoming::GuildUpdate;
use twilight_model::guild::Guild;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use crate::database::Database;
use crate::database::guilds::PartialGuild;

pub async fn fetch_and_set(
    db: &Database,
    discord_http: Arc<Client>,
    guild_id: Id<GuildMarker>
) -> Result<(), ()> {
    let mut guild = discord_http.guild(guild_id)
        .await.map_err(|_| ())?
        .model().await.map_err(|_| ())?;
    guild.roles.sort_by_cached_key(|role| role.position);
    set_guild(db, guild_id, PartialGuild {
        name: guild.name,
        icon: guild.icon,
        roles: guild.roles.iter().map(|role| role.id).collect()
    }).await
}

pub async fn on_guild_create(db: &Database, event: Guild) -> Result<(), ()> {
    let mut roles = event.roles.to_owned();
    roles.sort_by_cached_key(|role| role.position);
    set_guild(db, event.id, PartialGuild {
        name: event.name.to_owned(),
        icon: event.icon,
        roles: roles.iter().map(|role| role.id).collect()
    }).await
}

pub async fn on_guild_update(db: &Database, event: Box<GuildUpdate>) -> Result<(), ()> {
    let mut roles = event.roles.to_owned();
    roles.sort_by_cached_key(|role| role.position);
    set_guild(db, event.id, PartialGuild {
        name: event.name.to_owned(),
        icon: event.icon,
        roles: roles.iter().map(|role| role.id).collect()
    }).await
}

pub async fn set_guild(db: &Database, id: Id<GuildMarker>, guild: PartialGuild) -> Result<(), ()> {
    db.set_guild(id, guild).await.map_err(|_| ())
}

pub async fn delete_guild(db: &Database, id: Id<GuildMarker>) -> Result<(), ()> {
    db.delete_guild(id).await.map_err(|_| ())
}