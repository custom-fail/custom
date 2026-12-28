use crate::all_macro;
use crate::database::{Database, Db, DbRow};
use crate::models::case::{Case, CaseActionType};
use crate::utils::errors::Error;
use serde::Deserialize;
use sqlx::{QueryBuilder, Row};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

all_macro!(
    cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ));
    use crate::utils::messages::send_rendered_message;
    use std::sync::Arc;
    use twilight_model::http::interaction::InteractionResponseData;
    use twilight_model::id::marker::ChannelMarker;
);

pub struct ActionCount {
    pub action: u8,
    pub count: usize,
}

#[derive(Debug, Default, Clone)]
pub struct CaseFilter {
    pub member_id: Option<Id<UserMarker>>,
    pub moderator_id: Option<Id<UserMarker>>,
    pub action: Option<u8>,
    pub include_removed: bool,
    pub search: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseSortOrder {
    #[default]
    Descending,
    Ascending,
}

fn push_case_filters(qb: &mut QueryBuilder<Db>, guild_id: Id<GuildMarker>, filter: &CaseFilter) {
    qb.push(" WHERE guild_id = ");
    qb.push_bind(guild_id.get() as i64);

    if !filter.include_removed {
        qb.push(" AND removed = 0");
    }

    if let Some(member_id) = filter.member_id {
        qb.push(" AND member_id = ");
        qb.push_bind(member_id.get() as i64);
    }

    if let Some(moderator_id) = filter.moderator_id {
        qb.push(" AND moderator_id = ");
        qb.push_bind(moderator_id.get() as i64);
    }

    if let Some(action) = filter.action {
        qb.push(" AND action = ");
        qb.push_bind(action as i64);
    }

    if let Some(search) = &filter.search {
        let escaped = search
            .to_lowercase()
            .replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_");
        qb.push(" AND LOWER(reason) LIKE ");
        qb.push_bind(format!("%{escaped}%"));
        qb.push(" ESCAPE '!'");
    }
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

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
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
}

impl Database {
    pub async fn update_case_reason(
        &self,
        guild_id: Id<GuildMarker>,
        case_index: i64,
        reason: String,
    ) -> Result<Option<Case>, Error> {
        let row = sqlx::query(
            "UPDATE cases
             SET reason = $1
             WHERE guild_id = $2 AND case_index = $3 AND removed = 0
             RETURNING guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at",
        )
        .bind(reason)
        .bind(guild_id.get() as i64)
        .bind(case_index)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_case).transpose().map_err(Error::from)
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

    pub async fn list_cases(
        &self,
        guild_id: Id<GuildMarker>,
        filter: &CaseFilter,
        sort: CaseSortOrder,
        page: u64,
        limit: u64,
    ) -> Result<Vec<Case>, Error> {
        let offset = page
            .saturating_sub(1)
            .saturating_mul(limit)
            .min(i64::MAX as u64) as i64;
        let mut qb: QueryBuilder<Db> = QueryBuilder::new(
            "SELECT guild_id, case_index, moderator_id, member_id, action, reason, removed, duration, created_at FROM cases",
        );
        push_case_filters(&mut qb, guild_id, filter);
        match sort {
            CaseSortOrder::Descending => qb.push(" ORDER BY created_at DESC, case_index DESC"),
            CaseSortOrder::Ascending => qb.push(" ORDER BY created_at ASC, case_index ASC"),
        };
        qb.push(" LIMIT ");
        qb.push_bind(limit as i64);
        qb.push(" OFFSET ");
        qb.push_bind(offset);

        let rows = qb.build().fetch_all(&self.pool).await?;

        rows.into_iter()
            .map(row_to_case)
            .collect::<Result<Vec<_>, _>>()
            .map_err(Error::from)
    }

    pub async fn count_cases_by_action(
        &self,
        guild_id: Id<GuildMarker>,
        filter: &CaseFilter,
    ) -> Result<Vec<ActionCount>, Error> {
        let mut qb: QueryBuilder<Db> = QueryBuilder::new("SELECT action, COUNT(*) FROM cases");
        push_case_filters(&mut qb, guild_id, filter);
        qb.push(" GROUP BY action");

        let rows: Vec<(i64, i64)> = qb.build_query_as().fetch_all(&self.pool).await?;

        Ok(rows
            .into_iter()
            .map(|(action, count)| ActionCount {
                action: action as u8,
                count: count as usize,
            })
            .collect())
    }
}
