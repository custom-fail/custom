use std::{collections::HashMap, fs, sync::OnceLock};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use crate::database::Database;

use self::message::Message;

pub mod message;
pub mod render;

pub type Asset = HashMap<String, Message>;

pub struct AssetsManager {
    pub default: Asset,
    pub custom: HashMap<String, Asset>,
}

const DEFAULT_MESSAGES: &str = include_str!("../../messages.toml");
const ASSETS_CONFIG_PATH: &str = "./messages.toml";

static ASSETS: OnceLock<AssetsManager> = OnceLock::new();

fn parse_asset_config(asset: &str) -> Result<Asset, toml::de::Error> {
    toml::from_str(asset)
}

fn parse_custom_asset(asset_name: &str, raw: &str) -> Asset {
    let table = match toml::from_str::<toml::Table>(raw) {
        Ok(table) => table,
        Err(error) => {
            error!(
                asset = %asset_name,
                %error,
                "skipping unparseable custom asset from database"
            );
            return HashMap::new();
        }
    };

    let mut parsed = HashMap::with_capacity(table.len());
    for (message_key, value) in table {
        match value.try_into::<Message>() {
            Ok(message) => {
                parsed.insert(message_key, message);
            }
            Err(error) => {
                error!(
                    asset = %asset_name,
                    message = %message_key,
                    %error,
                    "skipping invalid message entry in custom asset"
                );
            }
        }
    }

    parsed
}

fn load_default(path: Option<String>) -> Asset {
    let path = path
        .or_else(|| std::env::var("MESSAGES_PATH").ok())
        .unwrap_or_else(|| ASSETS_CONFIG_PATH.to_string());

    match fs::read_to_string(&path) {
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

async fn load_custom_from_db(db: &Database) -> HashMap<String, Asset> {
    let rows = match db.get_assets().await {
        Ok(rows) => rows,
        Err(error) => {
            error!(
                %error,
                "failed to fetch custom assets from database, continuing with defaults only"
            );
            return HashMap::new();
        }
    };

    let mut custom = HashMap::new();
    for (name, raw) in rows {
        let asset = parse_custom_asset(&name, &raw);
        if !asset.is_empty() {
            info!(
                asset = %name,
                messages = asset.len(),
                "loaded custom message asset from database"
            );
            custom.insert(name, asset);
        }
    }

    custom
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GuildAssets(pub Vec<String>);

pub async fn init(db: &Database) -> &'static AssetsManager {
    if let Some(manager) = ASSETS.get() {
        return manager;
    }

    let manager = AssetsManager::load_with_db(db).await;
    if ASSETS.set(manager).is_err() {
        warn!("assets manager was already initialized before database load completed");
    }

    AssetsManager::global()
}

impl AssetsManager {
    async fn load_with_db(db: &Database) -> Self {
        let default = load_default(None);
        let custom = load_custom_from_db(db).await;
        Self { default, custom }
    }

    pub fn global() -> &'static Self {
        ASSETS.get_or_init(|| Self {
            default: load_default(None),
            custom: HashMap::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_custom_asset_keeps_valid_entries_and_skips_invalid_ones() {
        let raw = r#"
["commands.case.edit"]
content = "Custom edit"
ephemeral = true

["commands.broken"]
ephemeral = "not-a-boolean"

["commands.case.remove"]
content = "Custom remove"
"#;

        let parsed = parse_custom_asset("partial-pack", raw);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed["commands.case.edit"].content.as_deref(),
            Some("Custom edit")
        );
        assert_eq!(
            parsed["commands.case.remove"].content.as_deref(),
            Some("Custom remove")
        );
        assert!(!parsed.contains_key("commands.broken"));
    }

    #[test]
    fn parse_custom_asset_skips_invalid_toml_without_panicking() {
        let parsed = parse_custom_asset("corrupt-pack", "this is [ not valid toml ===");
        assert!(parsed.is_empty());
    }

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn loads_custom_assets_from_database_and_parses_what_it_can() {
        let db = Database::connect("sqlite:file:assets_test?mode=memory&cache=shared".to_string())
            .await
            .expect("in-memory sqlite should connect");

        sqlx::query("INSERT INTO assets (name, data) VALUES ($1, $2)")
            .bind("valid-pack")
            .bind(
                r#"
["commands.case.edit"]
content = "DB custom edit"
ephemeral = true
"#,
            )
            .execute(&db.pool)
            .await
            .unwrap();

        sqlx::query("INSERT INTO assets (name, data) VALUES ($1, $2)")
            .bind("partial-pack")
            .bind(
                r#"
["commands.case.remove"]
content = "DB partial remove"

["commands.case.edit"]
ephemeral = 12345
"#,
            )
            .execute(&db.pool)
            .await
            .unwrap();

        sqlx::query("INSERT INTO assets (name, data) VALUES ($1, $2)")
            .bind("broken-pack")
            .bind("[[[invalid toml")
            .execute(&db.pool)
            .await
            .unwrap();

        let manager = AssetsManager::load_with_db(&db).await;
        assert!(manager.default.contains_key("commands.case.edit"));
        assert_eq!(
            manager.custom["valid-pack"]["commands.case.edit"]
                .content
                .as_deref(),
            Some("DB custom edit")
        );
        assert_eq!(
            manager.custom["partial-pack"]["commands.case.remove"]
                .content
                .as_deref(),
            Some("DB partial remove")
        );
        assert!(!manager.custom["partial-pack"].contains_key("commands.case.edit"));
        assert!(!manager.custom.contains_key("broken-pack"));
    }
}
