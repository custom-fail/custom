use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::{MessageKey, interaction_user_data, register_guild};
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

    let user = interaction_user_data(&interaction.orginal);
    let mut template_context = context! {
        "user": user,
    };
    register_guild(&mut template_context, &context.db, guild_id);

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsSetup, &template_context)
            .await?,
        None,
    ))
}
