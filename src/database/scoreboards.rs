use crate::all_macro;
use crate::database::Database;
use crate::utils::errors::Error;
all_macro!(
    cfg(any(feature = "gateway", feature = "custom-clients"));
    use crate::database::Db;
    use sqlx::QueryBuilder;
);
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

// Stored as an integer (`0` = day, `1` = week) in SQL since SQLite does not support native enums.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i16)]
pub enum ScoreboardPeriod {
    Day = 0,
    Week = 1,
}

impl ScoreboardPeriod {
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "day" => Some(Self::Day),
            "week" => Some(Self::Week),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreboardEntry {
    pub user_id: Id<UserMarker>,
    pub score: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserScoreboardStats {
    pub score: u32,
    pub position: u32,
    pub next_higher_score: Option<u32>,
    pub next_lower_score: Option<u32>,
}

impl Database {
    pub async fn get_scoreboard_top(
        &self,
        guild_id: Id<GuildMarker>,
        period: ScoreboardPeriod,
        limit: u32,
    ) -> Result<Vec<ScoreboardEntry>, Error> {
        let rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT user_id, score
             FROM scoreboards
             WHERE guild_id = $1 AND period = $2
             ORDER BY score DESC, user_id ASC
             LIMIT $3",
        )
        .bind(guild_id.get() as i64)
        .bind(period as i16)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(user_id, score)| ScoreboardEntry {
                user_id: Id::new(user_id as u64),
                score: score as u32,
            })
            .collect())
    }

    pub async fn get_scoreboard_user_stats(
        &self,
        guild_id: Id<GuildMarker>,
        period: ScoreboardPeriod,
        user_id: Id<UserMarker>,
    ) -> Result<UserScoreboardStats, Error> {
        let (score, higher_count, next_higher, next_lower): (
            i64,
            i64,
            Option<i64>,
            Option<i64>,
        ) = sqlx::query_as(
            "WITH target AS (
                SELECT COALESCE(
                    (SELECT score FROM scoreboards WHERE guild_id = $1 AND period = $2 AND user_id = $3),
                    0
                ) AS score
            )
            SELECT
                target.score,
                (SELECT COUNT(*) FROM scoreboards WHERE guild_id = $1 AND period = $2 AND score > target.score),
                (SELECT score FROM scoreboards WHERE guild_id = $1 AND period = $2 AND score > target.score ORDER BY score ASC LIMIT 1),
                (SELECT score FROM scoreboards WHERE guild_id = $1 AND period = $2 AND score < target.score ORDER BY score DESC LIMIT 1)
            FROM target",
        )
        .bind(guild_id.get() as i64)
        .bind(period as i16)
        .bind(user_id.get() as i64)
        .fetch_one(&self.pool)
        .await?;

        Ok(UserScoreboardStats {
            score: score as u32,
            position: (higher_count + 1) as u32,
            next_higher_score: next_higher.map(|s| s as u32),
            next_lower_score: next_lower.map(|s| s as u32),
        })
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn increase_scores(
        &self,
        guild_id: Id<GuildMarker>,
        periods: &[ScoreboardPeriod],
        user_id: Id<UserMarker>,
        count: u32,
    ) -> Result<(), Error> {
        if periods.is_empty() {
            return Ok(());
        }

        let mut builder: QueryBuilder<Db> =
            QueryBuilder::new("INSERT INTO scoreboards (guild_id, period, user_id, score) ");
        builder.push_values(periods, |mut row, &period| {
            row.push_bind(guild_id.get() as i64)
                .push_bind(period as i16)
                .push_bind(user_id.get() as i64)
                .push_bind(count as i64);
        });
        builder.push(
            " ON CONFLICT (guild_id, period, user_id)
              DO UPDATE SET score = scoreboards.score + excluded.score",
        );

        builder.build().execute(&self.pool).await?;

        Ok(())
    }
}
