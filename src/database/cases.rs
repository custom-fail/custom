use crate::database::{Database, DbRow};
use crate::models::case::{Case, CaseActionType};
use crate::utils::errors::Error;
use sqlx::Row;
use std::sync::Arc;
use twilight_model::channel::message::MessageFlags;
use twilight_model::http::interaction::InteractionResponseData;
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, UserMarker};

pub struct ActionCount {
    pub action: u8,
    pub count: usize,
}

fn row_to_case(row: DbRow) -> Result<Case, sqlx::Error> {
    let guild_id: i64 = row.try_get("guild_id")?;
    let case_index: i64 = row.try_get("case_index")?;
    let moderator_id: i64 = row.try_get("moderator_id")?;
    let member_id: i64 = row.try_get("member_id")?;
    let action: i64 = row.try_get("action")?;
    let reason: Option<String> = row.try_get("reason")?;
    let removed: i64 = row.try_get("removed")?;
    let duration: Option<i64> = row.try_get("duration")?;
    let created_at: i64 = row.try_get("created_at")?;

    Ok(Case {
        moderator_id: Id::new(moderator_id as u64),
        created_at,
        guild_id: Id::new(guild_id as u64),
        member_id: Id::new(member_id as u64),
        action: CaseActionType::from(action as u8),
        reason,
        removed: removed != 0,
        duration,
        index: case_index as u16,
    })
}

async fn send_rendered_message(
    discord_http: &twilight_http::Client,
    channel_id: Id<ChannelMarker>,
    message: &InteractionResponseData,
) -> Result<(), Error> {
    let mut request = discord_http.create_message(channel_id);

    if let Some(allowed_mentions) = &message.allowed_mentions {
        request = request.allowed_mentions(Some(allowed_mentions));
    }
    if let Some(flags) = message.flags {
        let channel_flags = flags - MessageFlags::EPHEMERAL;
        if !channel_flags.is_empty() {
            request = request.flags(channel_flags);
        }
    }
    if let Some(content) = &message.content {
        request = request.content(content);
    }
    if let Some(embeds) = &message.embeds {
        request = request.embeds(embeds);
    }
    if let Some(components) = &message.components {
        request = request.components(components);
    }

    request
        .await
        .map_err(Error::from)?
        .model()
        .await
        .map_err(Error::from)?;

    Ok(())
}

impl Database {
    pub async fn create_case(
        &self,
        discord_http: Arc<twilight_http::Client>,
        case: Case,
        log_case: Option<(Id<ChannelMarker>, InteractionResponseData)>,
        dm_case: Option<(Id<UserMarker>, InteractionResponseData)>,
    ) -> Result<(), Error> {
        let action: u8 = case.action.clone().into();

        sqlx::query(
            "INSERT INTO cases (guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(case.guild_id.get() as i64)
        .bind(case.index as i64)
        .bind(case.moderator_id.get() as i64)
        .bind(case.member_id.get() as i64)
        .bind(action as i64)
        .bind(&case.reason)
        .bind(if case.removed { 1_i64 } else { 0_i64 })
        .bind(case.duration)
        .bind(case.created_at)
        .execute(&self.pool)
        .await?;

        if let Some((channel_id, case_message)) = log_case {
            send_rendered_message(&discord_http, channel_id, &case_message).await?;
        }

        if let Some((member_id, dm_message)) = dm_case {
            let channel = discord_http
                .create_private_channel(member_id)
                .await
                .map_err(Error::from)?
                .model()
                .await
                .map_err(Error::from)?;
            send_rendered_message(&discord_http, channel.id, &dm_message).await?;
        }

        Ok(())
    }

    pub async fn get_next_case_index(&self, guild_id: Id<GuildMarker>) -> Result<u64, Error> {
        let (next,): (i64,) = sqlx::query_as(
            "SELECT COALESCE(MAX(case_index), 0) + 1 FROM cases WHERE guild_id = $1",
        )
        .bind(guild_id.get() as i64)
        .fetch_one(&self.pool)
        .await?;

        Ok(next as u64)
    }

    pub async fn find_case(
        &self,
        guild_id: Id<GuildMarker>,
        case_index: i64,
        removed: bool,
    ) -> Result<Option<Case>, Error> {
        let row = sqlx::query(
            "SELECT guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at
             FROM cases
             WHERE guild_id = $1 AND case_index = $2 AND removed = $3",
        )
        .bind(guild_id.get() as i64)
        .bind(case_index)
        .bind(if removed { 1_i64 } else { 0_i64 })
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_case).transpose().map_err(Error::from)
    }

    pub async fn find_last_case(
        &self,
        guild_id: Id<GuildMarker>,
        member_id: Id<UserMarker>,
    ) -> Result<Option<Case>, Error> {
        let row = sqlx::query(
            "SELECT guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at
             FROM cases
             WHERE guild_id = $1 AND member_id = $2 AND removed = 0
             ORDER BY created_at DESC
             LIMIT 1",
        )
        .bind(guild_id.get() as i64)
        .bind(member_id.get() as i64)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_case).transpose().map_err(Error::from)
    }

    pub async fn list_cases(
        &self,
        guild_id: Id<GuildMarker>,
        member_id: Id<UserMarker>,
        action_type: Option<u8>,
        page: u64,
        limit: u64,
    ) -> Result<Vec<Case>, Error> {
        let offset = (page.saturating_sub(1) * limit) as i64;
        let rows = if let Some(action) = action_type {
            sqlx::query(
                "SELECT guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at
                 FROM cases
                 WHERE guild_id = $1 AND member_id = $2 AND removed = 0 AND action = $3
                 ORDER BY created_at DESC
                 LIMIT $4 OFFSET $5",
            )
            .bind(guild_id.get() as i64)
            .bind(member_id.get() as i64)
            .bind(action as i64)
            .bind(limit as i64)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query(
                "SELECT guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at
                 FROM cases
                 WHERE guild_id = $1 AND member_id = $2 AND removed = 0
                 ORDER BY created_at DESC
                 LIMIT $3 OFFSET $4",
            )
            .bind(guild_id.get() as i64)
            .bind(member_id.get() as i64)
            .bind(limit as i64)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?
        };

        rows.into_iter()
            .map(row_to_case)
            .collect::<Result<Vec<_>, _>>()
            .map_err(Error::from)
    }

    pub async fn count_cases_by_action(
        &self,
        guild_id: Id<GuildMarker>,
        member_id: Id<UserMarker>,
        action_type: Option<u8>,
    ) -> Result<Vec<ActionCount>, Error> {
        let rows: Vec<(i64, i64)> = if let Some(action) = action_type {
            sqlx::query_as(
                "SELECT action, COUNT(*)
                 FROM cases
                 WHERE guild_id = $1 AND member_id = $2 AND removed = 0 AND action = $3
                 GROUP BY action",
            )
            .bind(guild_id.get() as i64)
            .bind(member_id.get() as i64)
            .bind(action as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT action, COUNT(*)
                 FROM cases
                 WHERE guild_id = $1 AND member_id = $2 AND removed = 0
                 GROUP BY action",
            )
            .bind(guild_id.get() as i64)
            .bind(member_id.get() as i64)
            .fetch_all(&self.pool)
            .await?
        };

        Ok(rows
            .into_iter()
            .map(|(action, count)| ActionCount {
                action: action as u8,
                count: count as usize,
            })
            .collect())
    }

    pub async fn update_case_reason(
        &self,
        guild_id: Id<GuildMarker>,
        case_index: i64,
        reason: String,
    ) -> Result<(), Error> {
        sqlx::query(
            "UPDATE cases SET reason = $1 WHERE guild_id = $2 AND case_index = $3 AND removed = 0",
        )
        .bind(reason)
        .bind(guild_id.get() as i64)
        .bind(case_index)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn remove_case(
        &self,
        guild_id: Id<GuildMarker>,
        case_index: i64,
    ) -> Result<Option<Case>, Error> {
        let row = sqlx::query(
            "UPDATE cases
             SET removed = 1
             WHERE guild_id = $1 AND case_index = $2 AND removed = 0
             RETURNING guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at",
        )
        .bind(guild_id.get() as i64)
        .bind(case_index)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_case).transpose().map_err(Error::from)
    }
}
