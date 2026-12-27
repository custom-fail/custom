use std::sync::Arc;
use twilight_http::Client;
use warp::Filter;
use warp::http::StatusCode;
use crate::context::Context;
use crate::{all_macro, response_type};
#[cfg(feature = "api")]
use crate::gateway::clients::DiscordClients;

#[cfg(feature = "http-interactions")]
mod interactions;

all_macro!(
    cfg(feature = "api");
    mod login;
    mod guilds;
);

#[cfg(feature = "api")]
mod users {
    pub mod me;
}

pub fn get_all_routes(
    context: Arc<Context>,
    discord_http: Arc<Client>,
    #[cfg(feature = "api")] discord_clients: DiscordClients,
    #[cfg(feature = "http-interactions")] public_key: ed25519_dalek::VerifyingKey
) -> response_type!() {
    let filter = warp::path::end().map(|| {
        warp::reply::with_status("👀", StatusCode::OK)
    });

    #[cfg(feature = "http-interactions")]
    let filter = filter.or(interactions::filter(
        discord_http.clone(), context.to_owned(), public_key
    ));

    #[cfg(feature = "api")]
    let (sessions, authenticator) = {
        (
            Arc::new(crate::server::session::Sessions::default()),
            Arc::new(crate::server::session::Authenticator::with_random_key())
        )
    };

    #[cfg(feature = "api")]
    let filter = filter
        .or(login::login(authenticator.to_owned(), sessions.to_owned()))
        .or(users::me::run(authenticator.to_owned(), sessions.to_owned()))
        .or(guilds::cases::routes(
            context.to_owned(),
            authenticator.to_owned(),
            sessions.to_owned(),
        ))
        .or(guilds::_id::run(
            context.to_owned(),
            discord_http,
            discord_clients,
            authenticator.to_owned(),
            sessions.to_owned()
        ))
        .or(guilds::list(context, authenticator, sessions))
        .with(warp::trace::request());

    filter
}