use crate::database::Database;
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;

impl Database {
    pub async fn set_commands_as_synced(&self, _config: &GuildConfig) -> Result<(), Error> {
        todo!("Persist synced command bitfield for guild")
    }

    pub async fn are_commands_synced(&self, _config: &GuildConfig) -> Result<bool, Error> {
        todo!("Check if guild commands bitfield matches saved synced state")
    }
}
