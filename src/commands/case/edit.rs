use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::message_packs::render::append_rendered_message;
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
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
    let user_id = interaction.orginal.author_id().ok_or("Missing `user`")?;

    let case_index = *get_required_option!(
        interaction.options.get("number"),
        CommandOptionValue::Integer
    );

    let reason = get_required_option!(
        interaction.options.get("reason"),
        CommandOptionValue::String
    )
    .to_owned();

    if reason.len() > 512 {
        return Err(Error::from("Reason is too long"));
    }

    let mut case = context
        .db
        .find_case(guild_id, case_index, false)
        .await?
        .ok_or("There is no case with selected id")?;

    if case.moderator_id != user_id {
        return Err(Error::from("You can't edit cases created by someone else"));
    }

    context
        .db
        .update_case_reason(guild_id, case_index, reason.to_owned())
        .await?;

    case.reason = Some(reason);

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
        .render_message(MessageKey::CommandsCaseEdit, &template_context)
        .await?;
    append_rendered_message(&mut response, case_message);

    Ok((response, None))
}
