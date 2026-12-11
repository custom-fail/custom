use crate::database::Database;
use crate::utils::errors::Error;

impl Database {
    pub async fn get_assets(&self) -> Result<Vec<(String, String)>, Error> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, data FROM assets")
            .fetch_all(&self.pool)
            .await?;

        Ok(rows)
    }
}
