use std::sync::Arc;
use twilight_http::Client;
use twilight_model::gateway::payload::incoming::GuildAuditLogEntryCreate;
use twilight_model::guild::audit_log::{AuditLogChange, AuditLogEventType};
use twilight_util::snowflake::Snowflake;
use crate::message_packs::MessageKey;
use crate::context::Context;
use crate::models::case::{Case, CaseActionType};
use message_template::context;

pub async fn run(event: Box<GuildAuditLogEntryCreate>, discord_http: Arc<Client>, context: Arc<Context>) -> Result<(), ()> {
    let action_type = match event.action_type {
        AuditLogEventType::MemberKick => CaseActionType::Kick,
        AuditLogEventType::MemberBanAdd => CaseActionType::Ban,
        AuditLogEventType::MemberUpdate => CaseActionType::Timeout,
        _ => return Ok(())
    };

    let moderator_id = event.user_id.ok_or(())?;
    let guild_id = event.guild_id.ok_or(())?;
    let target_id = event.target_id.ok_or(())?;

    let guild_config = context.db.get_config(guild_id).await.map_err(|_| ())?;
    let moderation_config = guild_config.moderation.ok_or(())?;

    if !moderation_config.native_support {
        return Err(())
    }

    let change = event.changes.last().ok_or(())?;
    let created_at = event.id.timestamp();

    let duration = if let AuditLogChange::CommunicationDisabledUntil { old, new } = change {
        if old.is_some() { return Err(()) };
        if let Some(ends_on) = new {
            Some(ends_on.as_secs() - created_at / 1000)
        } else {
            return Err(())
        }
    } else if event.action_type == AuditLogEventType::MemberUpdate {
        return Ok(()) // its not a timeout
    } else { None };

    let moderator = discord_http.user(moderator_id).await.map_err(|_| ())?.model().await.map_err(|_| ())?;
    if moderator.bot { return Ok(()) }

    let count = context.db.get_next_case_index(guild_id).await.map_err(|_| ())?;

    let case = Case {
        moderator_id,
        created_at,
        guild_id,
        member_id: target_id.cast(),
        action: action_type,
        reason: event.reason.to_owned(),
        removed: false,
        duration,
        index: count as u16
    };

    let case_data = case.to_template_data();
    let moderator_data = case.fetch_moderator_template_data(&discord_http).await;

    let log_case_data = case_data.clone();
    let case_message = guild_config
        .message_packs
        .render_message(MessageKey::CaseModerationLog, move || {
            context! {
                "case": log_case_data,
                "moderator": moderator_data,
            }
        })
        .await
        .map_err(|_| ())?;

    let dm_case = if moderation_config.dm_case {
        let guild_data = case
            .fetch_guild_template_data(&context.db)
            .await
            .map_err(|_| ())?;
        let dm_message = guild_config
            .message_packs
            .render_message(MessageKey::CaseNonServer, move || {
                context! {
                    "case": case_data,
                    "guild": guild_data,
                }
            })
            .await
            .map_err(|_| ())?;
        Some((target_id.cast(), dm_message))
    } else {
        None
    };

    context
        .db
        .create_case(
            discord_http.clone(),
            case,
            case_message,
            dm_case,
            moderation_config.logs_channel,
        )
        .await
        .map_err(|_| ())?;

    Ok(())
}