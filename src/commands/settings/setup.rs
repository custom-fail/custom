use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::config::GuildConfig;
use message_template::Context as TemplateContext;
use std::sync::Arc;
use twilight_http::Client;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    _: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    let template_context =
        TemplateContext::new().with_interaction(&interaction.orginal, &context.db, guild_id);

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsSetup, &template_context)
            .await?,
        None,
    ))
}
