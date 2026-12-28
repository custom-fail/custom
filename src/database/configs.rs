use crate::database::Database;
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use tracing::info;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

impl Database {
    pub async fn get_config(&self, guild_id: Id<GuildMarker>) -> Result<GuildConfig, Error> {
        if let Some(config) = self.configs_cache.get(&guild_id) {
            return Ok(config.to_owned());
        }

        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM configs WHERE guild_id = $1")
            .bind(guild_id.get() as i64)
            .fetch_optional(&self.pool)
            .await?;

        let config = match row {
            Some((data,)) => serde_json::from_str(&data)?,
            None => GuildConfig::new(guild_id),
        };

        self.configs_cache.insert(guild_id, config.to_owned());
        info!(
            name: "cached guild config",
            cache_size = self.configs_cache.len(),
            %guild_id,
        );

        Ok(config)
    }

    #[cfg(feature = "api")]
    pub async fn save_config(
        &self,
        guild_id: Id<GuildMarker>,
        config: GuildConfig,
    ) -> Result<(), Error> {
        let data = serde_json::to_string(&config)?;

        sqlx::query(
            "INSERT INTO configs (guild_id, data) VALUES ($1, $2)
             ON CONFLICT(guild_id) DO UPDATE SET data = excluded.data",
        )
        .bind(guild_id.get() as i64)
        .bind(data)
        .execute(&self.pool)
        .await?;

        self.configs_cache.insert(guild_id, config);
        Ok(())
    }
}
