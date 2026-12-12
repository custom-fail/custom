use std::{
    collections::HashMap,
    fs,
    sync::{Arc, OnceLock},
};

use message_template::{Context as TemplateContext, Value as TemplateValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};
use tokio::sync::OnceCell;
use tracing::{error, info, warn};
use twilight_http::Client;
use twilight_model::{
    application::interaction::Interaction,
    id::{
        Id,
        marker::{GuildMarker, UserMarker},
    },
    user::User,
};

use crate::{
    database::Database,
    utils::avatars::{DEFAULT_AVATAR, get_avatar_url, get_guild_icon_url},
};

pub use self::keys::MessageKey;
use self::message::Message;

pub mod keys;
pub mod message;
pub mod render;

pub type MessagePack = HashMap<MessageKey, Message>;

pub struct MessagePacksManager {
    pub default: MessagePack,
    pub custom: HashMap<String, MessagePack>,
}

const DEFAULT_MESSAGES: &str = include_str!("../../messages.toml");
const DEFAULT_PACK_PATH: &str = "./messages.toml";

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

fn parse_custom_message_pack(pack_name: &str, raw: &str) -> MessagePack {
    let table = match toml::from_str::<toml::Table>(raw) {
        Ok(table) => table,
        Err(error) => {
            error!(
                pack = %pack_name,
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
                pack = %pack_name,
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
                    pack = %pack_name,
                    message = %message_key,
                    %error,
                    "skipping invalid message entry in message pack"
                );
            }
        }
    }

    parsed
}

fn load_default(path: Option<String>) -> MessagePack {
    let path = path
        .or_else(|| std::env::var("MESSAGES_PATH").ok())
        .unwrap_or_else(|| DEFAULT_PACK_PATH.to_string());

    match fs::read_to_string(&path) {
        Ok(file) => {
            info!(path = %path, "loaded default message pack");
            parse_message_pack(&file).unwrap_or_else(|err| panic!("Cannot parse {path}: {err}"))
        }
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound {
                warn!(
                    path = %path,
                    "message pack file not found, falling back to bundled defaults"
                );
            } else {
                error!(
                    path = %path,
                    %error,
                    "cannot read message pack file, falling back to bundled defaults"
                );
            }
            parse_message_pack(DEFAULT_MESSAGES)
                .expect("Cannot parse bundled default message configuration")
        }
    }
}

async fn load_custom_from_db(db: &Database) -> HashMap<String, MessagePack> {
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
    for (name, raw) in rows {
        let pack = parse_custom_message_pack(&name, &raw);
        if !pack.is_empty() {
            info!(
                pack = %name,
                messages = pack.len(),
                "loaded message pack from database"
            );
            custom.insert(name, pack);
        }
    }

    custom
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct GuildMessagePack {
    pub name: String,
    pub messages: u64,
}

impl GuildMessagePack {
    #[allow(dead_code)]
    pub fn new(name: impl Into<String>, messages: u64) -> Self {
        Self {
            name: name.into(),
            messages,
        }
    }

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
        let default = load_default(None);
        let custom = load_custom_from_db(db).await;
        Self { default, custom }
    }

    pub fn global() -> &'static Self {
        MESSAGE_PACKS.get_or_init(|| Self {
            default: load_default(None),
            custom: HashMap::new(),
        })
    }
}

pub fn user_data(user: &User) -> JsonValue {
    json!({
        "id": user.id,
        "username": user.name,
        "global_name": user.global_name,
        "discriminator": user.discriminator,
        "avatar": get_avatar_url(user.avatar, user.id),
    })
}

pub fn unknown_user_data(id: Id<UserMarker>) -> JsonValue {
    json!({
        "id": id,
        "username": "Unknown",
        "global_name": JsonValue::Null,
        "discriminator": 0,
        "avatar": DEFAULT_AVATAR,
    })
}

pub fn interaction_user_data(interaction: &Interaction) -> JsonValue {
    interaction
        .member
        .as_ref()
        .and_then(|member| member.user.as_ref())
        .or(interaction.user.as_ref())
        .map(user_data)
        .unwrap_or(JsonValue::Null)
}

pub async fn fetch_user_data(discord_http: &Client, user_id: Id<UserMarker>) -> JsonValue {
    match discord_http.user(user_id).await {
        Ok(response) => match response.model().await {
            Ok(user) => user_data(&user),
            Err(_) => unknown_user_data(user_id),
        },
        Err(_) => unknown_user_data(user_id),
    }
}

async fn guild_data(db: &Database, id: Id<GuildMarker>) -> JsonValue {
    match db.get_guild(id).await {
        Ok(guild) => json!({
            "id": id,
            "name": guild.name,
            "icon": guild.icon.map(|hash| get_guild_icon_url(Some(hash), id)),
        }),
        Err(_) => json!({
            "id": id,
            "name": JsonValue::Null,
            "icon": JsonValue::Null,
        }),
    }
}

pub fn register_guild(ctx: &mut TemplateContext<'_>, db: &Database, guild_id: Id<GuildMarker>) {
    let db = db.clone();
    let cache = Arc::new(OnceCell::new());
    ctx.register_async_function("guild", move |_| {
        let db = db.clone();
        let cache = Arc::clone(&cache);
        async move {
            let value = cache
                .get_or_init(|| async { TemplateValue::from(guild_data(&db, guild_id).await) })
                .await;
            Ok(value.clone())
        }
    });
}
