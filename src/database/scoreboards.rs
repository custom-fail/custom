use crate::database::Database;
use crate::utils::errors::Error;
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

impl Database {
    pub async fn get_by_position(
        &self,
        path: String,
        position: usize,
    ) -> Result<Option<u32>, Error> {
        let offset = position.saturating_sub(1) as i64;
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT score FROM scoreboards
             WHERE path = $1
             ORDER BY score DESC
             LIMIT 1 OFFSET $2",
        )
        .bind(path)
        .bind(offset)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|(score,)| score as u32))
    }

    pub async fn get_by_user(
        &self,
        path: String,
        user_id: Id<UserMarker>,
    ) -> Result<(u32, u32), Error> {
        let score = sqlx::query_as::<_, (i64,)>(
            "SELECT score FROM scoreboards WHERE path = $1 AND user_id = $2",
        )
        .bind(&path)
        .bind(user_id.get() as i64)
        .fetch_optional(&self.pool)
        .await?
        .map_or(0, |(score,)| score);

        let (position,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM scoreboards WHERE path = $1 AND score > $2")
                .bind(path)
                .bind(score)
                .fetch_one(&self.pool)
                .await?;

        Ok((score as u32, position as u32))
    }

    pub async fn get_all(&self, path: String, limit: isize) -> Result<Vec<(String, u32)>, Error> {
        let rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT user_id, score FROM scoreboards
             WHERE path = $1
             ORDER BY score DESC
             LIMIT $2",
        )
        .bind(path)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(user_id, score)| ((user_id as u64).to_string(), score as u32))
            .collect())
    }

    pub async fn increase(
        &self,
        path: String,
        user_id: Id<UserMarker>,
        count: u8,
    ) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO scoreboards (path, user_id, score) VALUES ($1, $2, $3)
             ON CONFLICT(path, user_id) DO UPDATE SET score = score + excluded.score",
        )
        .bind(path)
        .bind(user_id.get() as i64)
        .bind(count as i64)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
