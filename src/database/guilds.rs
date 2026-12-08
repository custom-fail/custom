use crate::database::{Database, Db};
use crate::utils::errors::Error;
use serde::{Deserialize, Serialize};
use sqlx::QueryBuilder;
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, RoleMarker};
use twilight_model::util::ImageHash;

#[derive(Serialize, Deserialize, Debug)]
pub struct PartialGuild {
    pub name: String,
    pub icon: Option<ImageHash>,
    pub roles: Vec<Id<RoleMarker>>,
}

impl Database {
    pub async fn set_guild(
        &self,
        id: Id<GuildMarker>,
        guild: PartialGuild,
    ) -> Result<(), Error> {
        let data = serde_json::to_string(&guild)?;

        sqlx::query(
            "INSERT INTO guilds (guild_id, data) VALUES ($1, $2)
             ON CONFLICT(guild_id) DO UPDATE SET data = excluded.data",
        )
        .bind(id.get() as i64)
        .bind(data)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_guild(&self, id: Id<GuildMarker>) -> Result<PartialGuild, Error> {
        let (data,): (String,) =
            sqlx::query_as("SELECT data FROM guilds WHERE guild_id = $1")
                .bind(id.get() as i64)
                .fetch_one(&self.pool)
                .await?;

        serde_json::from_str(&data).map_err(Error::from)
    }

    pub async fn delete_guild(&self, id: Id<GuildMarker>) -> Result<(), Error> {
        sqlx::query("DELETE FROM guilds WHERE guild_id = $1")
            .bind(id.get() as i64)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    pub async fn guild_exists(&self, id: Id<GuildMarker>) -> Result<bool, Error> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT guild_id FROM guilds WHERE guild_id = $1 LIMIT 1")
                .bind(id.get() as i64)
                .fetch_optional(&self.pool)
                .await?;

        Ok(row.is_some())
    }

    pub async fn filter_mutual_guilds(
        &self,
        ids: &[Id<GuildMarker>],
    ) -> Result<Vec<Id<GuildMarker>>, Error> {
        if ids.is_empty() {
            return Ok(vec![]);
        }

        let mut builder: QueryBuilder<Db> =
            QueryBuilder::new("SELECT guild_id FROM guilds WHERE guild_id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id.get() as i64);
        }
        separated.push_unseparated(")");

        let rows: Vec<(i64,)> = builder.build_query_as().fetch_all(&self.pool).await?;

        Ok(rows
            .into_iter()
            .map(|(guild_id,)| Id::new(guild_id as u64))
            .collect())
    }
}
