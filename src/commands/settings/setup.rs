use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::{MessageKey, guild_data, interaction_user_data};
use crate::models::config::GuildConfig;
use message_template::context;
use std::sync::Arc;
use twilight_http::Client;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    _: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    let guild = guild_data(&context.db, guild_id).await;
    let user = interaction_user_data(&interaction.orginal);
    let template_context = context! {
        "guild": guild,
        "user": user,
    };

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsSetup, &template_context)
            .await?,
        None,
    ))
}
