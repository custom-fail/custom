use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use twilight_model::user::CurrentUserGuild;

use crate::context::Context;
use crate::server::error::{MapErrorIntoInternalRejection, Rejection};
use crate::server::session::AuthorizationInformation;

pub fn has_guild_permissions(guild: &CurrentUserGuild, required: Permissions) -> bool {
    guild.owner
        || guild.permissions.contains(Permissions::ADMINISTRATOR)
        || guild.permissions.intersects(required)
}

pub async fn verify_guild_permissions(
    guild_id: Id<GuildMarker>,
    required: Permissions,
    info: &AuthorizationInformation,
    context: &Context,
) -> Result<CurrentUserGuild, warp::Rejection> {
    let guilds = info
        .http
        .current_user_guilds()
        .await
        .map_rejection()?
        .model()
        .await
        .map_rejection()?;

    let guild = guilds
        .into_iter()
        .find(|guild| guild.id == guild_id && has_guild_permissions(guild, required))
        .ok_or_else(|| reject!(Rejection::Forbidden))?;

    let is_mutual = context.db.guild_exists(guild_id).await.map_rejection()?;
    if !is_mutual {
        return err!(Rejection::NotMutualGuild);
    }

    Ok(guild)
}
