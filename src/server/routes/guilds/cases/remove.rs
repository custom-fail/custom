use std::sync::Arc;

use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use warp::{Filter, Reply};

use crate::context::Context;
use crate::server::error::{MapErrorIntoInternalRejection, Rejection};
use crate::server::routes::guilds::cases::REQUIRED_WRITE_PERMISSIONS;
use crate::server::routes::guilds::permissions::verify_guild_permissions;
use crate::server::session::{Authenticator, AuthorizationInformation, Sessions, authorize_user};
use crate::{response_type, with_value};

type GuildId = Id<GuildMarker>;

pub fn run(
    context: Arc<Context>,
    authenticator: Arc<Authenticator>,
    sessions: Arc<Sessions>,
) -> response_type!() {
    warp::delete()
        .and(warp::path!("guilds" / GuildId / "cases" / i64))
        .and(authorize_user(authenticator, sessions))
        .and(with_value!(context))
        .and_then(handle)
}

async fn handle(
    guild_id: GuildId,
    case_index: i64,
    info: Arc<AuthorizationInformation>,
    context: Arc<Context>,
) -> Result<impl Reply, warp::Rejection> {
    if case_index <= 0 {
        return err!(Rejection::BadRequest(
            "case_index must be a positive integer".to_string()
        ));
    }

    verify_guild_permissions(guild_id, REQUIRED_WRITE_PERMISSIONS, &info, &context).await?;

    let removed_case = context
        .db
        .remove_case(guild_id, case_index)
        .await
        .map_rejection()?
        .ok_or_else(|| reject!(Rejection::NotFound(format!("Case #{case_index} not found"))))?;

    Ok(warp::reply::json(&removed_case))
}
