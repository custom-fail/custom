use crate::assets::render::append_rendered_message;
use crate::commands::ResponseData;
use crate::commands::context::{InteractionContext, InteractionHelpers};
use crate::context::Context;
use crate::database::Database;
use crate::models::case::{Case, CaseActionType};
use crate::models::config::GuildConfig;
use crate::models::config::moderation::MuteMode;
use crate::models::task::{Task, TaskAction};
use crate::utils::constants::duration::{DAY, MINUTE};
use crate::utils::errors::Error;
use crate::utils::modals::{ModalBuilder, RepetitiveTextInput};
use crate::utils::uppercase::FirstLetterToUpperCase;
use crate::{extract, get_option, get_required_option};
use chrono::Utc;
use humantime::Duration;
use message_template::context;
use std::str::FromStr;
use std::sync::Arc;
use twilight_http::Client;
use twilight_http::error::ErrorType;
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
    if let Some(target_user) = interaction.orginal.target_id() {
        let response =
            create_modal(interaction.command_text, target_user).to_interaction_response_data();
        return Ok((response, Some(InteractionResponseType::Modal)));
    }

    extract!(interaction.orginal, guild_id, member);
    extract!(&member, user);

    let user_id = user.id;

    let target_id =
        *get_required_option!(interaction.options.get("member"), CommandOptionValue::User);

    let reason = get_option!(
        interaction.options.get("reason"),
        CommandOptionValue::String
    )
    .cloned();

    let case_type = command_to_action_type(interaction.command_text.as_str(), &config)
        .ok_or("Cannot find any action type matching command name")?;

    let moderation_config = &config.moderation.ok_or("This module is disabled")?;

    let target_member = get_target_member(&discord_http, guild_id, target_id)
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
            let duration = Duration::from_str(duration.as_str())
                .map_err(|_| "Invalid duration string (try 3m, 10s, 2d)")?;
            let end_at = Utc::now().timestamp() + (duration.as_secs() as i64);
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

            let mut roles = target_member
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
                .roles(&roles)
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
        created_at: Utc::now().timestamp_millis(),
        guild_id,
        member_id: target_id,
        action: case_type,
        reason,
        removed: false,
        duration: duration.map(|(d, _)| d.as_secs() as i64),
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

    let case_data = case.to_template_data();
    let moderator = case.fetch_moderator_template_data(&discord_http).await;

    let log_case_data = case_data.clone();
    let log_moderator = moderator.clone();
    let case_message = config
        .assets
        .render_message(&context.assets, "case.moderation-log", move || {
            context! {
                "case": log_case_data,
                "moderator": log_moderator,
            }
        })
        .await?;

    let dm_case = if moderation_config.dm_case {
        let guild_data = case.fetch_guild_template_data(&context.db).await?;
        let dm_case_data = case_data.clone();
        let dm_message = config
            .assets
            .render_message(&context.assets, "case.non-server", move || {
                context! {
                    "case": dm_case_data,
                    "guild": guild_data,
                }
            })
            .await?;
        Some((target_id, dm_message))
    } else {
        None
    };

    let result_case = context
        .db
        .create_case(
            discord_http.to_owned(),
            case,
            case_message.clone(),
            dm_case,
            moderation_config.logs_channel,
        )
        .await
        .err();

    let has_error = result_action.is_some() || result_case.is_some();
    let action_status = format!("{result_action:?}");
    let case_status = format!("{result_case:?}");

    let command_asset = format!("commands.{}", interaction.command_text);
    let asset_key = if config
        .assets
        .has_message(&context.assets, &command_asset)
        .await
    {
        command_asset.as_str()
    } else {
        "commands.moderation.execute"
    };

    let mut response = config
        .assets
        .render_message(&context.assets, asset_key, move || {
            context! {
                "case": case_data,
                "moderator": moderator,
                "hasError": has_error,
                "actionStatus": action_status,
                "caseStatus": case_status,
            }
        })
        .await?;
    append_rendered_message(&mut response, case_message);

    Ok((response, None))
}

/// Return true when the duration is correct
fn verify_mute_duration(duration: Duration) -> bool {
    let duration_millis = duration.as_millis() as usize;
    duration_millis > MINUTE && duration_millis < DAY * 90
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

fn create_modal(command_name: String, target_id: Id<GenericMarker>) -> ModalBuilder {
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

    modal.add_repetitive_component(RepetitiveTextInput::Reason)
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
    member: PartialMember,
) -> Result<bool, Error> {
    let guild = db.get_guild(guild_id).await?;

    let target_role_index = get_highest_role_pos(&guild.roles, &target_member.roles);

    let moderator_role_index = get_highest_role_pos(&guild.roles, &member.roles);

    Ok(target_role_index < moderator_role_index)
}
