use crate::database::Database;
use crate::gateway::clients::ClientData;
use crate::utils::errors::Error;
use twilight_model::id::Id;

impl Database {
    pub async fn get_clients(&self) -> Result<Vec<ClientData>, Error> {
        let rows: Vec<(i64, String)> =
            sqlx::query_as("SELECT application_id, token FROM clients")
                .fetch_all(&self.pool)
                .await?;

        Ok(rows
            .into_iter()
            .map(|(application_id, token)| ClientData {
                application_id: Id::new(application_id as u64),
                token,
            })
            .collect())
    }
}
