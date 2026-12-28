use std::sync::Arc;

use serde::Deserialize;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use warp::{Filter, Reply};

use crate::context::Context;
use crate::server::error::{MapErrorIntoInternalRejection, Rejection};
use crate::server::routes::guilds::cases::REQUIRED_WRITE_PERMISSIONS;
use crate::server::routes::guilds::permissions::verify_guild_permissions;
use crate::server::session::{Authenticator, AuthorizationInformation, Sessions, authorize_user};
use crate::utils::constants::MAX_REASON_LENGTH;
use crate::{response_type, with_value};

type GuildId = Id<GuildMarker>;

#[derive(Debug, Deserialize)]
struct Body {
    reason: String,
}

pub fn run(
    context: Arc<Context>,
    authenticator: Arc<Authenticator>,
    sessions: Arc<Sessions>,
) -> response_type!() {
    warp::patch()
        .and(warp::path!("guilds" / GuildId / "cases" / i64))
        .and(authorize_user(authenticator, sessions))
        .and(warp::body::content_length_limit(4 * 1024))
        .and(warp::body::json::<Body>())
        .and(with_value!(context))
        .and_then(handle)
}

async fn handle(
    guild_id: GuildId,
    case_index: i64,
    info: Arc<AuthorizationInformation>,
    body: Body,
    context: Arc<Context>,
) -> Result<impl Reply, warp::Rejection> {
    if case_index <= 0 {
        return err!(Rejection::BadRequest(
            "case_index must be a positive integer".to_string()
        ));
    }

    if body.reason.trim().is_empty() {
        return err!(Rejection::BadRequest("reason cannot be empty".to_string()));
    }

    if body.reason.chars().count() > MAX_REASON_LENGTH {
        return err!(Rejection::BadRequest(format!(
            "reason must be at most {MAX_REASON_LENGTH} characters"
        )));
    }

    verify_guild_permissions(guild_id, REQUIRED_WRITE_PERMISSIONS, &info, &context).await?;

    let updated_case = context
        .db
        .update_case_reason(guild_id, case_index, body.reason)
        .await
        .map_rejection()?
        .ok_or_else(|| reject!(Rejection::NotFound(format!("Case #{case_index} not found"))))?;

    Ok(warp::reply::json(&updated_case))
}
