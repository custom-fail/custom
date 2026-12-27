use std::sync::Arc;
use serde::{Deserialize, Serialize};
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use twilight_model::user::CurrentUserGuild;
use warp::{Filter, Reply};
use crate::context::Context;
use crate::{response_type, with_value};
use crate::server::error::MapErrorIntoInternalRejection;
use crate::server::session::{Authenticator, AuthorizationInformation, authorize_user, Sessions};

pub mod _id;
pub mod cases;
pub mod permissions;

#[derive(Serialize, Deserialize)]
struct Response {
    guilds: Vec<CurrentUserGuild>,
    mutual: Vec<Id<GuildMarker>>
}

pub fn list(context: Arc<Context>, authenticator: Arc<Authenticator>, sessions: Arc<Sessions>) -> response_type!() {
    let with_context = with_value!(context);

    warp::get()
        .and(warp::path("guilds"))
        .and(warp::path::end())
        .and(authorize_user(authenticator, sessions))
        .and(with_context)
        .and_then(run)
}

async fn run(
    info: Arc<AuthorizationInformation>,
    context: Arc<Context>
) -> Result<impl Reply, warp::Rejection> {
    let guilds = info.http.current_user_guilds()
        .await.map_rejection()?.model().await.map_rejection()?;

    let ids: Vec<Id<GuildMarker>> = guilds
        .iter().map(|guild| guild.id).collect();

    let mutual = context.db.filter_mutual_guilds(&ids).await.map_rejection()?;

    Ok(warp::reply::json(&Response { guilds, mutual }))
}