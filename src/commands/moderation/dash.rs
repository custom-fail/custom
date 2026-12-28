use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::models::config::GuildConfig;
use crate::models::config::moderation::MuteMode;
use crate::utils::errors::Error;
use crate::utils::modals::{ModalBuilder, RepetitiveTextInput};
use crate::{get_option, get_required_option};
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::application::command::CommandType;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::http::interaction::InteractionResponseType;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    discord_http: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    let moderation_config = config
        .moderation
        .as_ref()
        .ok_or("This module is disabled")?;
    let require_reasons = moderation_config.require_reasons;

    let action = get_required_option!(
        interaction.options.get("action"),
        CommandOptionValue::String
    );

    let command_name = match action.as_str() {
        "mute" => match moderation_config.mute_mode {
            MuteMode::Timeout => "timeout",
            _ => "mute",
        },
        other => other,
    };

    if !context
        .permissions
        .can_use_any(
            &discord_http,
            &interaction.orginal,
            &[
                (CommandType::ChatInput, command_name),
                (CommandType::User, command_name),
            ],
        )
        .await?
    {
        return Err(Error::from(
            "Missing Permissions: You do not have permission to use this command",
        ));
    }

    let modal = if *action == "warn" {
        ModalBuilder::new("a:warn-d".to_string(), "Warn".to_string())
            .add_repetitive_component(RepetitiveTextInput::Member)
            .add_repetitive_component(RepetitiveTextInput::Reason(require_reasons))
    } else if *action == "mute" {
        ModalBuilder::new("a:mute-d".to_string(), "Mute".to_string())
            .add_repetitive_component(RepetitiveTextInput::Member)
            .add_repetitive_component(RepetitiveTextInput::Duration(true))
            .add_repetitive_component(RepetitiveTextInput::Reason(require_reasons))
    } else if *action == "timeout" {
        ModalBuilder::new("a:timeout-d".to_string(), "Timeout".to_string())
            .add_repetitive_component(RepetitiveTextInput::Member)
            .add_repetitive_component(RepetitiveTextInput::Duration(true))
            .add_repetitive_component(RepetitiveTextInput::Reason(require_reasons))
    } else if *action == "kick" {
        ModalBuilder::new("a:kick-d".to_string(), "Kick".to_string())
            .add_repetitive_component(RepetitiveTextInput::Member)
            .add_repetitive_component(RepetitiveTextInput::Reason(require_reasons))
    } else if *action == "ban" {
        ModalBuilder::new("a:ban-d".to_string(), "Ban".to_string())
            .add_repetitive_component(RepetitiveTextInput::Member)
            .add_repetitive_component(RepetitiveTextInput::Duration(false))
            .add_repetitive_component(RepetitiveTextInput::Reason(require_reasons))
    } else {
        return Err(Error::from("Unknown action"));
    };

    Ok((
        modal.to_interaction_response_data(),
        Some(InteractionResponseType::Modal),
    ))
}
