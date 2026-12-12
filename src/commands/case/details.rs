use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::message_packs::render::append_rendered_message;
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::config::GuildConfig;
use crate::{extract, get_option, get_required_option};
use message_template::Context as TemplateContext;
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    discord_http: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    let case_index = *get_required_option!(
        interaction.options.get("number"),
        CommandOptionValue::Integer
    );

    let case = context
        .db
        .find_case(guild_id, case_index, false)
        .await?
        .ok_or("Cannot find case with selected id")?;

    let template_context = TemplateContext::new().with_interaction_case(
        &interaction.orginal,
        &case,
        &context.db,
        &discord_http,
    );

    let case_message = config
        .message_packs
        .render_message(MessageKey::CaseModerationLog, &template_context)
        .await?;

    let mut response = config
        .message_packs
        .render_message(MessageKey::CommandsCaseDetails, &template_context)
        .await?;
    append_rendered_message(&mut response, case_message);

    Ok((response, None))
}
