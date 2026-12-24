use std::{collections::HashMap, sync::OnceLock};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use crate::database::Database;

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
pub use self::context::MessageContextExt;
pub use self::keys::MessageKey;
use self::message::Message;

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
pub mod context;
pub mod keys;
pub mod message;
pub mod render;

pub type MessagePack = HashMap<MessageKey, Message>;

pub struct MessagePacksManager {
    pub default: MessagePack,
    pub custom: HashMap<u64, MessagePack>,
}

const DEFAULT_MESSAGE_PACK_TOML: &str = include_str!("../../messages.toml");

static MESSAGE_PACKS: OnceLock<MessagePacksManager> = OnceLock::new();

fn parse_message_pack(raw: &str) -> Result<MessagePack, String> {
    let table = toml::from_str::<toml::Table>(raw).map_err(|err| err.to_string())?;
    let mut parsed = HashMap::with_capacity(table.len());

    for (message_key, value) in table {
        let key = MessageKey::from_key(&message_key)
            .ok_or_else(|| format!("unknown message key '{message_key}'"))?;
        let message = value
            .try_into::<Message>()
            .map_err(|err| format!("invalid message '{message_key}': {err}"))?;
        parsed.insert(key, message);
    }

    Ok(parsed)
}

fn parse_custom_message_pack(pack_id: u64, raw: &str) -> MessagePack {
    let table = match toml::from_str::<toml::Table>(raw) {
        Ok(table) => table,
        Err(error) => {
            error!(
                pack_id,
                %error,
                "skipping unparseable message pack from database"
            );
            return HashMap::new();
        }
    };

    let mut parsed = HashMap::with_capacity(table.len());
    for (message_key, value) in table {
        let Some(key) = MessageKey::from_key(&message_key) else {
            error!(
                pack_id,
                message = %message_key,
                "skipping unknown message key in message pack"
            );
            continue;
        };

        match value.try_into::<Message>() {
            Ok(message) => {
                parsed.insert(key, message);
            }
            Err(error) => {
                error!(
                    pack_id,
                    message = %message_key,
                    %error,
                    "skipping invalid message entry in message pack"
                );
            }
        }
    }

    parsed
}

fn load_default() -> MessagePack {
    parse_message_pack(DEFAULT_MESSAGE_PACK_TOML)
        .expect("Cannot parse bundled default message configuration")
}

async fn load_custom_from_db(db: &Database) -> HashMap<u64, MessagePack> {
    let rows = match db.get_message_packs().await {
        Ok(rows) => rows,
        Err(error) => {
            error!(
                %error,
                "failed to fetch message packs from database, continuing with defaults only"
            );
            return HashMap::new();
        }
    };

    let mut custom = HashMap::new();
    for (id, raw) in rows {
        let pack = parse_custom_message_pack(id, &raw);
        if !pack.is_empty() {
            info!(
                pack_id = id,
                messages = pack.len(),
                "loaded message pack from database"
            );
            custom.insert(id, pack);
        }
    }

    custom
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuildMessagePack {
    pub id: u64,
    pub messages: u64,
}

impl GuildMessagePack {
    pub const fn contains(&self, key: MessageKey) -> bool {
        (self.messages & key.bit()) != 0
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct GuildMessagePacks(pub Vec<GuildMessagePack>);

pub async fn init(db: &Database) -> &'static MessagePacksManager {
    if let Some(manager) = MESSAGE_PACKS.get() {
        return manager;
    }

    let manager = MessagePacksManager::load_with_db(db).await;
    if MESSAGE_PACKS.set(manager).is_err() {
        warn!("message packs manager was already initialized before database load completed");
    }

    MessagePacksManager::global()
}

impl MessagePacksManager {
    async fn load_with_db(db: &Database) -> Self {
        let default = load_default();
        let custom = load_custom_from_db(db).await;
        Self { default, custom }
    }

    pub fn global() -> &'static Self {
        MESSAGE_PACKS.get_or_init(|| Self {
            default: load_default(),
            custom: HashMap::new(),
        })
    }
}
