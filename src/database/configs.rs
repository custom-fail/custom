use crate::database::Database;
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

impl Database {
    pub async fn get_config(&self, _guild_id: Id<GuildMarker>) -> Result<GuildConfig, Error> {
        todo!("Fetch GuildConfig from cache or database")
    }

    pub async fn save_config(
        &self,
        _guild_id: Id<GuildMarker>,
        _config: GuildConfig,
    ) -> Result<(), Error> {
        todo!("Upsert GuildConfig in database and invalidate cache")
    }
}
