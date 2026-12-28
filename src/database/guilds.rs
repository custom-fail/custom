use crate::all_macro;
use crate::database::Database;
use crate::utils::errors::Error;
use serde::{Deserialize, Serialize};
#[cfg(any(feature = "gateway", feature = "custom-clients", feature = "api"))]
use twilight_http::Client;
all_macro!(
    cfg(feature = "api");
    use crate::database::Db;
    use sqlx::QueryBuilder;
);
use twilight_model::channel::{Channel, ChannelType};
use twilight_model::guild::{Permissions, Role};
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, RoleMarker};
use twilight_model::util::ImageHash;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PartialRole {
    pub id: Id<RoleMarker>,
    pub name: String,
    pub color: u32,
    pub position: i64,
    pub permissions: Permissions,
    pub managed: bool,
    pub hoist: bool,
    pub mentionable: bool,
}

impl From<&Role> for PartialRole {
    fn from(role: &Role) -> Self {
        Self {
            id: role.id,
            name: role.name.clone(),
            color: role.colors.primary_color,
            position: role.position,
            permissions: role.permissions,
            managed: role.managed,
            hoist: role.hoist,
            mentionable: role.mentionable,
        }
    }
}

impl From<Role> for PartialRole {
    fn from(role: Role) -> Self {
        Self {
            id: role.id,
            name: role.name,
            color: role.colors.primary_color,
            position: role.position,
            permissions: role.permissions,
            managed: role.managed,
            hoist: role.hoist,
            mentionable: role.mentionable,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PartialChannel {
    pub id: Id<ChannelMarker>,
    pub name: Option<String>,
    pub kind: ChannelType,
    pub position: Option<i32>,
    pub parent_id: Option<Id<ChannelMarker>>,
}

impl From<&Channel> for PartialChannel {
    fn from(channel: &Channel) -> Self {
        Self {
            id: channel.id,
            name: channel.name.clone(),
            kind: channel.kind,
            position: channel.position,
            parent_id: channel.parent_id,
        }
    }
}

impl From<Channel> for PartialChannel {
    fn from(channel: Channel) -> Self {
        Self {
            id: channel.id,
            name: channel.name,
            kind: channel.kind,
            position: channel.position,
            parent_id: channel.parent_id,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PartialGuild {
    pub name: String,
    pub icon: Option<ImageHash>,
    pub roles: Vec<PartialRole>,
    pub rules_channel_id: Option<Id<ChannelMarker>>,
    pub channels: Vec<PartialChannel>,
}

#[cfg(any(feature = "gateway", feature = "custom-clients", feature = "api"))]
impl PartialGuild {
    pub fn sort(&mut self) {
        self.roles.sort_by_key(|role| role.position);
        self.channels.sort_by_key(|channel| channel.position);
    }
}

impl Database {
    #[cfg(any(feature = "gateway", feature = "custom-clients", feature = "api"))]
    pub async fn fetch_and_set_guild(
        &self,
        discord_http: &Client,
        guild_id: Id<GuildMarker>,
    ) -> Result<PartialGuild, Error> {
        let guild = discord_http.guild(guild_id).await?.model().await?;
        let channels = discord_http.guild_channels(guild_id).await?.model().await?;

        let mut partial = PartialGuild {
            name: guild.name,
            icon: guild.icon,
            roles: guild.roles.into_iter().map(PartialRole::from).collect(),
            rules_channel_id: guild.rules_channel_id,
            channels: channels.into_iter().map(PartialChannel::from).collect(),
        };
        partial.sort();

        self.set_guild(guild_id, partial.clone()).await?;
        Ok(partial)
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients", feature = "api"))]
    pub async fn set_guild(&self, id: Id<GuildMarker>, guild: PartialGuild) -> Result<(), Error> {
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

    pub async fn get_guild(&self, id: Id<GuildMarker>) -> Result<Option<PartialGuild>, Error> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM guilds WHERE guild_id = $1")
            .bind(id.get() as i64)
            .fetch_optional(&self.pool)
            .await?;

        row.map(|(data,)| serde_json::from_str(&data))
            .transpose()
            .map_err(Error::from)
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn delete_guild(&self, id: Id<GuildMarker>) -> Result<(), Error> {
        sqlx::query("DELETE FROM guilds WHERE guild_id = $1")
            .bind(id.get() as i64)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    #[cfg(feature = "api")]
    pub async fn guild_exists(&self, id: Id<GuildMarker>) -> Result<bool, Error> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT guild_id FROM guilds WHERE guild_id = $1 LIMIT 1")
                .bind(id.get() as i64)
                .fetch_optional(&self.pool)
                .await?;

        Ok(row.is_some())
    }

    #[cfg(feature = "api")]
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
