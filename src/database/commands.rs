use crate::database::Database;
use crate::models::config::GuildConfig;
use crate::server::guild::commands::bitfield::get_enabled_bitfield;
use crate::utils::errors::Error;

impl Database {
    pub async fn set_commands_as_synced(&self, config: &GuildConfig) -> Result<(), Error> {
        let bitfield = get_enabled_bitfield(config).to_string();

        sqlx::query(
            "INSERT INTO command_sync (guild_id, bitfield) VALUES ($1, $2)
             ON CONFLICT(guild_id) DO UPDATE SET bitfield = excluded.bitfield",
        )
        .bind(config.guild_id.get() as i64)
        .bind(bitfield)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn are_commands_synced(&self, config: &GuildConfig) -> Result<bool, Error> {
        let bitfield = get_enabled_bitfield(config).to_string();

        let row: Option<(String,)> =
            sqlx::query_as("SELECT bitfield FROM command_sync WHERE guild_id = $1")
                .bind(config.guild_id.get() as i64)
                .fetch_optional(&self.pool)
                .await?;

        Ok(row.map_or(false, |(saved,)| saved == bitfield))
    }
}
