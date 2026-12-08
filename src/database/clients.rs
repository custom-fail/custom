use crate::database::Database;
use crate::gateway::clients::ClientData;
use crate::utils::errors::Error;

impl Database {
    pub async fn get_clients(&self) -> Result<Vec<ClientData>, Error> {
        todo!("Load custom Discord client credentials from database")
    }
}
