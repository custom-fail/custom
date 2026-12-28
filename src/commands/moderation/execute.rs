use crate::commands::ResponseData;
use crate::commands::context::{InteractionContext, InteractionHelpers};
use crate::context::Context;
use crate::database::Database;
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::case::{Case, CaseActionType};
use crate::models::config::GuildConfig;
use crate::models::config::moderation::MuteMode;
use crate::models::task::{Task, TaskAction};
use crate::utils::constants::MAX_REASON_LENGTH;
use crate::utils::constants::duration::{DAY, MINUTE};
use crate::utils::duration::parse_duration;
use crate::utils::errors::Error;
use crate::utils::modals::{ModalBuilder, RepetitiveTextInput};
use crate::utils::uppercase::FirstLetterToUpperCase;
use crate::{extract, get_option, get_required_option};
use jiff::SignedDuration;
use message_template::Context as TemplateContext;
use std::sync::Arc;
use twilight_http::Client;
use twilight_http::error::ErrorType;
use twilight_model::application::command::CommandType;
use twilight_model::application::interaction::InteractionData;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::guild::{Member, PartialMember};
use twilight_model::http::interaction::InteractionResponseType;
use twilight_model::id::Id;
use twilight_model::id::marker::{GenericMarker, GuildMarker, RoleMarker, UserMarker};
use twilight_model::util::datetime::Timestamp;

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

    if let Some(target_user) = interaction.orginal.target_id() {
        if !context
            .permissions
            .can_use_any(
                &discord_http,
                &interaction.orginal,
                &[(CommandType::User, interaction.command_text.as_str())],
            )
            .await?
        {
            return Err(Error::from(
                "Missing Permissions: You do not have permission to use this command",
            ));
        }

        let response = create_modal(
            interaction.command_text,
            target_user,
            moderation_config.require_reasons,
        )
        .to_interaction_response_data();
        return Ok((response, Some(InteractionResponseType::Modal)));
    }

    if let Some(InteractionData::ModalSubmit(modal_data)) = &interaction.orginal.data {
        let is_dash = modal_data
            .custom_id
            .split(':')
            .nth(1)
            .is_some_and(|id| id.ends_with("-d"));

        let allowed = if is_dash {
            let command_name = match interaction.command_text.as_str() {
                "mute" => match moderation_config.mute_mode {
                    MuteMode::Timeout => "timeout",
                    _ => "mute",
                },
                other => other,
            };
            context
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
        } else {
            context
                .permissions
                .can_use_any(
                    &discord_http,
                    &interaction.orginal,
                    &[(CommandType::User, interaction.command_text.as_str())],
                )
                .await?
        };

        if !allowed {
            return Err(Error::from(
                "Missing Permissions: You do not have permission to use this command",
            ));
        }
    }

    let target_id =
        *get_required_option!(interaction.options.get("member"), CommandOptionValue::User);
    let resolved_target = interaction
        .orginal
        .resolved()
        .and_then(|resolved| resolved.users.get(&target_id));

    extract!(&interaction.orginal, guild_id, member);
    let guild_id = *guild_id;
    extract!(&member, user);

    let user_id = user.id;

    let reason = get_option!(
        interaction.options.get("reason"),
        CommandOptionValue::String
    )
    .cloned();

    if let Some(reason) = &reason
        && reason.chars().count() > MAX_REASON_LENGTH
    {
        return Err(Error::from(format!(
            "Reason can't be longer than {MAX_REASON_LENGTH} characters"
        )));
    }

    let case_type = command_to_action_type(interaction.command_text.as_str(), &config)
        .ok_or("Cannot find any action type matching command name")?;

    if moderation_config.require_reasons && reason.as_deref().is_none_or(|r| r.trim().is_empty()) {
        return Err(Error::from("Reason is required"));
    }

    let mut target_member = get_target_member(&discord_http, guild_id, target_id)
        .await
        .map_err(Error::from)?;

    if let Some(target_member) = &target_member {
        if !check_position(&context.db, guild_id, target_member, member).await? {
            return Err(Error::from(
                "Missing Permissions: Cannot execute moderation action on user with higher role",
            ));
        }
    }

    let duration = get_option!(
        interaction.options.get("duration"),
        CommandOptionValue::String
    );

    let duration = match duration {
        Some(duration) => {
            let duration = parse_duration(duration.as_str())
                .ok_or("Invalid duration string (try 3m, 10s, 2d)")?;
            let end_at = jiff::Timestamp::now()
                .checked_add(duration)
                .map_err(|_| "Invalid duration string (try 3m, 10s, 2d)")?
                .as_second();
            Some((duration, end_at))
        }
        None => None,
    };

    if [CaseActionType::Mute, CaseActionType::Timeout].contains(&case_type) {
        let (duration, end_at) = duration.ok_or("Duration is required to mute user")?;
        let timestamp = Timestamp::from_secs(end_at).ok();

        if case_type == CaseActionType::Timeout {
            discord_http
                .update_guild_member(guild_id, target_id)
                .communication_disabled_until(timestamp)
                .await
                .map_err(Error::from)?
                .model()
                .await
                .map_err(Error::from)?;
        } else {
            if !verify_mute_duration(duration) {
                return Err(Error::from(
                    "Mutes in the role mode must be for min `1m` and max `90d`",
                ));
            }

            let roles = &mut target_member
                .as_mut()
                .ok_or(
                    "You can mute only user server members (User left or didn't join this server)",
                )?
                .roles;
            roles.push(
                moderation_config
                    .mute_role
                    .ok_or("There is no role for muted users set")?,
            );

            discord_http
                .update_guild_member(config.guild_id, target_id)
                .roles(roles)
                .await
                .map_err(Error::from)?;

            context
                .db
                .create_task(Task {
                    execute_at: end_at * 1000,
                    guild_id,
                    action: TaskAction::RemoveMuteRole(target_id),
                })
                .await?;
        }
    };

    let index = context.db.get_next_case_index(guild_id).await? as u16;

    let case = Case {
        moderator_id: user_id,
        created_at: jiff::Timestamp::now().as_millisecond(),
        guild_id,
        member_id: target_id,
        action: case_type,
        reason,
        removed: false,
        duration: duration.map(|(d, _)| d.as_secs()),
        index,
    };

    let result_action = match interaction.command_text.as_str() {
        "kick" => discord_http
            .remove_guild_member(guild_id, target_id)
            .await
            .err(),
        "ban" => {
            if let Some((_, end_at)) = duration {
                context
                    .db
                    .create_task(Task {
                        execute_at: end_at * 1000,
                        guild_id,
                        action: TaskAction::RemoveBan(target_id),
                    })
                    .await?;
            };
            discord_http.create_ban(guild_id, target_id).await.err()
        }
        _ => None,
    };

    let target_user = target_member
        .as_ref()
        .map(|member| &member.user)
        .or(resolved_target);

    let mut template_context = TemplateContext::new()
        .with_case(&case, &context.db, &discord_http)
        .with_user(user)
        .with_moderator(user.id, Some(user), &discord_http)
        .with_member(target_id, target_user, &discord_http);

    let log_case = match moderation_config.logs_channel {
        Some(channel_id) => Some((
            channel_id,
            config
                .message_packs
                .render_message(MessageKey::CaseModerationLog, &template_context)
                .await?,
        )),
        None => None,
    };

    let dm_case = if moderation_config.dm_case {
        let dm_message = config
            .message_packs
            .render_message(MessageKey::CaseNonServer, &template_context)
            .await?;
        Some((target_id, dm_message))
    } else {
        None
    };

    let result_case = context
        .db
        .create_case(discord_http.to_owned(), case, log_case, dm_case)
        .await
        .err();

    let has_error = result_action.is_some() || result_case.is_some();
    template_context.insert("hasError", has_error);
    template_context.insert("actionStatus", format!("{result_action:?}"));
    template_context.insert("caseStatus", format!("{result_case:?}"));

    let response = config
        .message_packs
        .render_message(MessageKey::CommandsModerationExecute, &template_context)
        .await?;

    Ok((response, None))
}

/// Return true when the duration is correct
fn verify_mute_duration(duration: SignedDuration) -> bool {
    duration > MINUTE && duration < DAY * 90
}

fn command_to_action_type(command_name: &str, config: &GuildConfig) -> Option<CaseActionType> {
    let action_type = match command_name {
        "warn" => CaseActionType::Warn,
        "timeout" | "mute" => match config.moderation.as_ref()?.mute_mode {
            MuteMode::Timeout => CaseActionType::Timeout,
            MuteMode::Role => CaseActionType::Mute,
            MuteMode::DependOnCommand => {
                if command_name == "mute" {
                    CaseActionType::Mute
                } else {
                    CaseActionType::Timeout
                }
            }
        },
        "kick" => CaseActionType::Kick,
        "ban" => CaseActionType::Ban,
        _ => return None,
    };

    Some(action_type)
}

fn create_modal(
    command_name: String,
    target_id: Id<GenericMarker>,
    require_reasons: bool,
) -> ModalBuilder {
    let modal = ModalBuilder::new(
        format!("a:{}:{target_id}", command_name),
        command_name.to_owned().first_to_uppercase(),
    );

    let modal = if ["mute", "timeout"].contains(&&*command_name) {
        modal.add_repetitive_component(RepetitiveTextInput::Duration(true))
    } else if "ban" == &*command_name {
        modal.add_repetitive_component(RepetitiveTextInput::Duration(false))
    } else {
        modal
    };

    modal.add_repetitive_component(RepetitiveTextInput::Reason(require_reasons))
}

/// Fetch the guild member, but when the response status is 404 it return `Result::Ok(Option::None)`
async fn get_target_member(
    discord_http: &Arc<Client>,
    guild_id: Id<GuildMarker>,
    member_id: Id<UserMarker>,
) -> Result<Option<Member>, Error> {
    match discord_http.guild_member(guild_id, member_id).await {
        Ok(value) => Ok(Some(value.model().await.map_err(Error::from)?)),
        Err(err) => match err.kind() {
            ErrorType::Response { status, .. } => {
                if status == &404 {
                    Ok(None)
                } else {
                    Err(Error::from(err))
                }
            }
            _ => Err(Error::from(err)),
        },
    }
}

/// Get the highest role from array by checking positions in the sorted array of guild roles
fn get_highest_role_pos(
    sorted_roles: &[crate::database::guilds::PartialRole],
    target_roles: &[Id<RoleMarker>],
) -> usize {
    let mut target_role_index = 0;
    for role in target_roles {
        let position = sorted_roles
            .iter()
            .position(|pos_role| pos_role.id == *role)
            .unwrap_or(0);
        if target_role_index < position {
            target_role_index = position
        }
    }
    target_role_index
}

/// Checks is position of the moderator role higher then position of the target role
async fn check_position(
    db: &Database,
    guild_id: Id<GuildMarker>,
    target_member: &Member,
    member: &PartialMember,
) -> Result<bool, Error> {
    let guild = db
        .get_guild(guild_id)
        .await?
        .ok_or("Guild not found in cache")?;

    let target_role_index = get_highest_role_pos(&guild.roles, &target_member.roles);

    let moderator_role_index = get_highest_role_pos(&guild.roles, &member.roles);

    Ok(target_role_index < moderator_role_index)
}
