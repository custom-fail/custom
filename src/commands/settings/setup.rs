use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::MessageKey;
use crate::models::config::GuildConfig;
use message_template::context;
use std::sync::Arc;
use twilight_http::Client;

pub async fn run(
    interaction: InteractionContext,
    _: Arc<Context>,
    _: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsSetup, move || {
                context! {
                    "guildId": guild_id,
                }
            })
            .await?,
        None,
    ))
}
