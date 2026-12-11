use crate::assets::GuildAssets;
use crate::models::config::activity::Top;
use crate::models::config::commands::Commands;
use crate::models::config::moderation::Moderation;
use serde::{Deserialize, Serialize};
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker};

use self::automod::actions::BucketAction;

pub mod activity;
pub mod automod;
pub mod commands;
pub mod moderation;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GuildConfig {
    pub guild_id: Id<GuildMarker>,
    pub application_id: Option<Id<ApplicationMarker>>,
    #[serde(default)]
    pub assets: GuildAssets,
    pub enabled_commands: Commands,
    pub moderation: Option<Moderation>,
    pub premium: bool,
    pub top: Option<Top>,
}

impl GuildConfig {
    pub fn new(guild_id: Id<GuildMarker>) -> Self {
        Self {
            guild_id,
            application_id: None,
            assets: GuildAssets::default(),
            enabled_commands: Default::default(),
            moderation: None,
            premium: false,
            top: None,
        }
    }

    pub fn get_bucket_action(&self, key: &str) -> Option<BucketAction> {
        self.moderation
            .as_ref()?
            .automod
            .as_ref()
            .map(|a| a.bucket_actions.get(key).cloned())?
    }
}
