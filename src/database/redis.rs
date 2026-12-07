use crate::database::mongodb::MongoDBConnection;
#[cfg(feature = "api")]
use crate::models::config::GuildConfig;
#[cfg(feature = "api")]
use crate::server::guild::commands::bitfield::get_enabled_bitfield;
use crate::utils::errors::Error;
use futures_util::StreamExt;
use redis::AsyncCommands;
use redis::{Client, RedisError};
use serde::{Deserialize, Serialize};
#[cfg(any(feature = "gateway", feature = "custom-clients"))]
use serde_json::json;
use std::str::FromStr;
#[cfg(feature = "api")]
use tokio::sync::mpsc::UnboundedSender;
#[cfg(feature = "api")]
use tokio::sync::mpsc::error::SendError;
use tracing::info;
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, RoleMarker, UserMarker};
use twilight_model::util::ImageHash;

#[derive(Serialize, Deserialize, Debug)]
pub struct PartialGuild {
    pub name: String,
    pub icon: Option<ImageHash>,
    pub roles: Vec<Id<RoleMarker>>,
}

#[derive(Clone)]
pub struct RedisConnection {
    pub client: Client,
    #[cfg(feature = "api")]
    pub pub_sub_tx: UnboundedSender<Id<GuildMarker>>,
}

macro_rules! connection {
    ($self: expr) => {
        $self.client.get_multiplexed_async_connection().await
    };
}

impl RedisConnection {
    pub fn connect(url: String) -> Result<Self, RedisError> {
        let client = Client::open(url)?;

        #[cfg(feature = "api")]
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Id<GuildMarker>>();

        #[cfg(feature = "api")]
        {
            let client = client.to_owned();
            tokio::spawn(async move {
                while let Some(guild_id) = rx.recv().await {
                    client
                        .get_multiplexed_async_connection()
                        .await
                        .expect("Cannot get redis connection")
                        .publish("configs", guild_id.to_string())
                        .await
                        .expect("Error while sending pubsub message")
                }
            });
        }

        Ok(Self {
            client,
            #[cfg(feature = "api")]
            pub_sub_tx: tx,
        })
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn set_guild(
        &self,
        id: Id<GuildMarker>,
        guild: PartialGuild,
    ) -> Result<(), RedisError> {
        let mut connection = connection!(self)?;
        let data = json!(guild).to_string();
        connection.set(format!("guilds.{id}"), data).await
    }

    pub async fn get_guild(&self, id: Id<GuildMarker>) -> Result<PartialGuild, Error> {
        let mut connection = connection!(self).map_err(Error::from)?;
        let data: String = connection
            .get(format!("guilds.{id}"))
            .await
            .map_err(Error::from)?;
        serde_json::from_str(data.as_str()).map_err(Error::from)
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn delete_guild(&self, id: Id<GuildMarker>) -> Result<(), RedisError> {
        let mut connection = connection!(self)?;
        connection.del(format!("guilds.{id}")).await
    }

    pub async fn get_by_position(
        &self,
        path: String,
        position: usize,
    ) -> Result<Option<u32>, RedisError> {
        let mut connection = connection!(self)?;
        let result: Vec<u32> = connection
            .zrevrange_withscores(path, (position - 1) as isize, (position - 1) as isize)
            .await?;
        Ok(result.first().cloned())
    }

    pub async fn get_by_user(
        &self,
        path: String,
        user_id: Id<UserMarker>,
    ) -> Result<(u32, u32), RedisError> {
        let mut connection = connection!(self)?;
        let user_id = user_id.to_string();
        let score = connection.zscore(path.clone(), user_id.clone()).await?;
        let position = connection.zrevrank(path, user_id).await?;
        Ok((score, position))
    }

    #[cfg(feature = "api")]
    pub async fn guild_exists(&self, id: Id<GuildMarker>) -> Result<bool, RedisError> {
        let mut connection = connection!(self)?;
        connection.exists(format!("guilds.{id}")).await
    }

    pub async fn get_all(
        &self,
        path: String,
        limit: isize,
    ) -> Result<Vec<(String, u32)>, RedisError> {
        let mut connection = connection!(self)?;
        connection.zrevrange_withscores(path, 0, limit - 1).await
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn increase(
        &self,
        path: String,
        user_id: Id<UserMarker>,
        count: u8,
    ) -> Result<(), RedisError> {
        let mut connection = connection!(self)?;
        connection.zincr(path, user_id.to_string(), count).await
    }

    #[cfg(feature = "api")]
    pub async fn set_commands_as_synced(&self, config: &GuildConfig) -> Result<(), RedisError> {
        let mut connection = connection!(self)?;
        let bitfield = get_enabled_bitfield(&config);
        let _: () = connection
            .set(
                format!("commands.{}", config.guild_id),
                bitfield.to_string(),
            )
            .await?;

        Ok(())
    }

    #[cfg(feature = "api")]
    pub async fn are_commands_synced(&self, config: &GuildConfig) -> Result<bool, RedisError> {
        let mut connection = connection!(self)?;
        let bitfield = get_enabled_bitfield(&config);
        let response: Option<String> = connection
            .get(format!("commands.{}", config.guild_id))
            .await?;

        Ok(response.map_or_else(|| false, |v| v == bitfield.to_string()))
    }

    pub async fn watch_config_updates(
        &self,
        mongodb: &MongoDBConnection,
    ) -> Result<(), RedisError> {
        let mut pubsub = self.client.get_async_pubsub().await?;
        pubsub.subscribe("configs").await?;

        while let Some(message) = pubsub.on_message().next().await {
            const ERROR: &str = "Received invalid payload instead of guild id";
            let id: String = message.get_payload().expect(ERROR);
            let id: Id<GuildMarker> = Id::from_str(id.as_str()).expect(ERROR);
            mongodb.configs_cache.remove(&id);

            info!(
                name: "removed config from cache due to update",
                cache_size = mongodb.configs_cache.len(),
                guild_id = %id,
            );
        }

        Ok(())
    }

    #[cfg(feature = "api")]
    pub async fn announce_config_update(
        &self,
        guild_id: Id<GuildMarker>,
    ) -> Result<(), SendError<Id<GuildMarker>>> {
        self.pub_sub_tx.send(guild_id)
    }
}
