pub mod cases;
#[cfg(any(feature = "tasks", feature = "custom-clients"))]
pub mod clients;
pub mod commands;
pub mod configs;
pub mod guilds;
pub mod scoreboards;
pub mod tasks;

use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use dashmap::DashMap;
use std::sync::Arc;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

#[derive(Clone)]
pub struct Database {
    pub configs_cache: Arc<DashMap<Id<GuildMarker>, GuildConfig>>,
}

impl Database {
    pub async fn connect(_url: String) -> Result<Self, Error> {
        todo!("Connect to database")
    }
}
