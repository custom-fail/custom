use crate::database::Database;
use crate::utils::errors::Error;

impl Database {
    pub async fn get_message_packs(&self) -> Result<Vec<(String, String)>, Error> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, data FROM message_packs")
            .fetch_all(&self.pool)
            .await?;

        Ok(rows)
    }
}
