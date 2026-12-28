use std::sync::Arc;

use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use twilight_model::user::CurrentUserGuild;
use warp::Filter;
use warp::ws::Ws;

use crate::{response_type, with_value};
use crate::context::Context;
use crate::gateway::clients::DiscordClients;
use crate::server::guild::editing::GuildsEditing;
use crate::server::guild::ws::handle_connection;
use crate::server::routes::guilds::permissions::verify_guild_permissions;
use crate::server::session::{Authenticator, AuthorizationInformation, Sessions, query_authorize_user};

type GuildId = Id<GuildMarker>;

pub fn run(
    context: Arc<Context>,
    discord_http: Arc<twilight_http::Client>,
    discord_clients: DiscordClients,
    authenticator: Arc<Authenticator>,
    sessions: Arc<Sessions>
) -> response_type!() {
    let with_context = with_value!(context);
    let with_discord_http = with_value!(discord_http);
    let with_clients = with_value!(discord_clients);

    let guilds_editing = Arc::new(GuildsEditing::default());
    let with_guilds_editing = with_value!(guilds_editing);

    warp::path!("guilds" / GuildId)
        .and(query_authorize_user(authenticator, sessions))
        .and(with_context.clone())
        .and_then(check_guild)
        .and(warp::ws())
        .and(with_context)
        .and(with_discord_http)
        .and(with_clients)
        .and(with_guilds_editing)
        .map(|
            (info, guild): (Arc<AuthorizationInformation>, CurrentUserGuild),
            ws: Ws,
            context: Arc<Context>,
            discord_http: Arc<twilight_http::Client>,
            discord_clients: DiscordClients,
            guilds_editing: Arc<GuildsEditing>
        | {
            let context = context.clone();
            let discord_clients = discord_clients.clone();
            let discord_http = discord_http.clone();
            let guilds_editing = guilds_editing.clone();
            ws.on_upgrade(move |ws| {
                handle_connection(
                    context,
                    discord_http,
                    discord_clients,
                    ws,
                    info,
                    guild,
                    guilds_editing
                )
            })
        })
}

const MINIMAL_REQUIRED_PERMISSIONS: Permissions = Permissions::MANAGE_GUILD;

async fn check_guild(
    guild_id: Id<GuildMarker>,
    info: Arc<AuthorizationInformation>,
    context: Arc<Context>
) -> Result<(Arc<AuthorizationInformation>, CurrentUserGuild), warp::Rejection> {
    let guild = verify_guild_permissions(guild_id, MINIMAL_REQUIRED_PERMISSIONS, &info, &context).await?;

    Ok((info, guild))
}
