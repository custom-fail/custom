use std::sync::Arc;
use twilight_http::Client;
use twilight_model::gateway::payload::incoming::GuildAuditLogEntryCreate;
use twilight_model::guild::audit_log::{AuditLogChange, AuditLogEventType};
use twilight_util::snowflake::Snowflake;
use crate::context::Context;
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::case::{Case, CaseActionType};
use message_template::Context as TemplateContext;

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

    let template_context = TemplateContext::new()
        .with_case(&case, &context.db, &discord_http)
        .with_moderator(moderator.id, Some(&moderator), &discord_http);

    let log_case = match moderation_config.logs_channel {
        Some(channel_id) => Some((
            channel_id,
            guild_config
                .message_packs
                .render_message(MessageKey::CaseModerationLog, &template_context)
                .await
                .map_err(|_| ())?,
        )),
        None => None,
    };

    let dm_case = if moderation_config.dm_case {
        let dm_message = guild_config
            .message_packs
            .render_message(MessageKey::CaseNonServer, &template_context)
            .await
            .map_err(|_| ())?;
        Some((target_id.cast(), dm_message))
    } else {
        None
    };

    context
        .db
        .create_case(discord_http.clone(), case, log_case, dm_case)
        .await
        .map_err(|_| ())?;

    Ok(())
}