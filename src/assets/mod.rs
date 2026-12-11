use std::{collections::HashMap, sync::Arc};

use serde::{Deserialize, Serialize};
use tokio::fs;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

use self::message::Message;

pub mod message;
pub mod render;

pub type Asset = HashMap<String, Arc<Message>>;

pub struct AssetsManager {
    pub default: Asset,
    pub custom: RwLock<HashMap<String, Arc<Asset>>>,
}

const DEFAULT_MESSAGES: &str = include_str!("../../messages.toml");
const ASSETS_CONFIG_PATH: &str = "./messages.toml";

fn parse_asset_config(asset: &str) -> Result<Asset, toml::de::Error> {
    toml::from_str(asset)
}

async fn load_default(path: Option<String>) -> Asset {
    let path = path
        .or_else(|| std::env::var("MESSAGES_PATH").ok())
        .unwrap_or_else(|| ASSETS_CONFIG_PATH.to_string());

    match fs::read_to_string(&path).await {
        Ok(file) => {
            info!(path = %path, "loaded default message assets");
            parse_asset_config(&file).unwrap_or_else(|err| panic!("Cannot parse {path}: {err}"))
        }
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound {
                warn!(
                    path = %path,
                    "message assets file not found, falling back to bundled defaults"
                );
            } else {
                error!(
                    path = %path,
                    %error,
                    "cannot read message assets file, falling back to bundled defaults"
                );
            }
            parse_asset_config(DEFAULT_MESSAGES)
                .expect("Cannot parse bundled default message configuration")
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GuildAssets(pub Vec<String>);

impl AssetsManager {
    pub async fn new() -> Self {
        Self {
            default: load_default(None).await,
            custom: Default::default(),
        }
    }
}
