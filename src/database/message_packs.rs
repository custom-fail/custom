use crate::database::Database;
use crate::utils::errors::Error;

impl Database {
    pub async fn get_message_packs(&self) -> Result<Vec<(u64, String)>, Error> {
        let rows: Vec<(i64, String)> = sqlx::query_as("SELECT id, data FROM message_packs")
            .fetch_all(&self.pool)
            .await?;

        Ok(rows
            .into_iter()
            .map(|(id, data)| (id as u64, data))
            .collect())
    }
}
