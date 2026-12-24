use crate::all_macro;
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use dashmap::DashMap;
use std::sync::Arc;
use tracing::info;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

all_macro!(
    cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ));
    pub mod cases;
    pub mod scoreboards;
);
#[cfg(any(feature = "tasks", feature = "custom-clients", feature = "api"))]
pub mod clients;
#[cfg(feature = "api")]
pub mod commands;
pub mod configs;
#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions",
    feature = "api"
))]
pub mod guilds;
pub mod message_packs;
#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions",
    feature = "tasks"
))]
pub mod tasks;

#[cfg(all(
    feature = "sqlite",
    any(feature = "gateway", feature = "custom-clients", feature = "api")
))]
pub type Db = sqlx::Sqlite;
#[cfg(feature = "sqlite")]
pub type DbPool = sqlx::SqlitePool;
#[cfg(all(
    feature = "sqlite",
    any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions",
        feature = "tasks"
    )
))]
pub type DbRow = sqlx::sqlite::SqliteRow;

#[cfg(all(
    feature = "postgres",
    not(feature = "sqlite"),
    any(feature = "gateway", feature = "custom-clients", feature = "api")
))]
pub type Db = sqlx::Postgres;
#[cfg(all(feature = "postgres", not(feature = "sqlite")))]
pub type DbPool = sqlx::PgPool;
#[cfg(all(
    feature = "postgres",
    not(feature = "sqlite"),
    any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions",
        feature = "tasks"
    )
))]
pub type DbRow = sqlx::postgres::PgRow;

#[derive(Clone)]
pub struct Database {
    pub pool: DbPool,
    pub configs_cache: Arc<DashMap<Id<GuildMarker>, GuildConfig>>,
}

impl Database {
    #[cfg(feature = "sqlite")]
    pub async fn connect(url: String) -> Result<Self, Error> {
        use sqlx::sqlite::{
            SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous,
        };
        use std::str::FromStr;
        use std::time::Duration;

        let options = SqliteConnectOptions::from_str(&url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(16)
            .connect_with(options)
            .await?;

        init_schema(&pool).await?;
        info!("connected to SQLite database");

        Ok(Self {
            pool,
            configs_cache: Arc::new(DashMap::new()),
        })
    }

    #[cfg(all(feature = "postgres", not(feature = "sqlite")))]
    pub async fn connect(url: String) -> Result<Self, Error> {
        use sqlx::postgres::PgPoolOptions;

        let pool = PgPoolOptions::new()
            .max_connections(16)
            .connect(&url)
            .await?;

        init_schema(&pool).await?;
        info!("connected to PostgreSQL database");

        Ok(Self {
            pool,
            configs_cache: Arc::new(DashMap::new()),
        })
    }
}

#[cfg(feature = "sqlite")]
async fn init_schema(pool: &DbPool) -> Result<(), sqlx::Error> {
    let statements = [
        "CREATE TABLE IF NOT EXISTS configs (
            guild_id INTEGER PRIMARY KEY,
            data TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS cases (
            guild_id INTEGER NOT NULL,
            case_index INTEGER NOT NULL,
            moderator_id INTEGER NOT NULL,
            member_id INTEGER NOT NULL,
            action INTEGER NOT NULL,
            reason TEXT,
            removed INTEGER NOT NULL DEFAULT 0,
            duration INTEGER,
            created_at INTEGER NOT NULL,
            PRIMARY KEY (guild_id, case_index)
        )",
        "CREATE INDEX IF NOT EXISTS idx_cases_guild_member
            ON cases (guild_id, member_id, removed, created_at DESC)",
        "CREATE TABLE IF NOT EXISTS tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            execute_at INTEGER NOT NULL,
            guild_id INTEGER NOT NULL,
            action_type TEXT NOT NULL,
            user_id INTEGER NOT NULL
        )",
        "CREATE INDEX IF NOT EXISTS idx_tasks_execute_at
            ON tasks (execute_at)",
        "CREATE INDEX IF NOT EXISTS idx_tasks_lookup
            ON tasks (guild_id, action_type, user_id)",
        "CREATE TABLE IF NOT EXISTS clients (
            application_id INTEGER PRIMARY KEY,
            token TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS guilds (
            guild_id INTEGER PRIMARY KEY,
            data TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS scoreboards (
            guild_id INTEGER NOT NULL,
            period INTEGER NOT NULL,
            user_id INTEGER NOT NULL,
            score INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (guild_id, period, user_id)
        )",
        "CREATE INDEX IF NOT EXISTS idx_scoreboards_rank
            ON scoreboards (guild_id, period, score DESC, user_id)",
        "CREATE TABLE IF NOT EXISTS command_sync (
            guild_id INTEGER PRIMARY KEY,
            bitfield TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS message_packs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            data TEXT NOT NULL
        )",
    ];

    for sql in statements {
        sqlx::query(sql).execute(pool).await?;
    }

    Ok(())
}

#[cfg(all(feature = "postgres", not(feature = "sqlite")))]
async fn init_schema(pool: &DbPool) -> Result<(), sqlx::Error> {
    let statements = [
        "CREATE TABLE IF NOT EXISTS configs (
            guild_id BIGINT PRIMARY KEY,
            data TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS cases (
            guild_id BIGINT NOT NULL,
            case_index BIGINT NOT NULL,
            moderator_id BIGINT NOT NULL,
            member_id BIGINT NOT NULL,
            action BIGINT NOT NULL,
            reason TEXT,
            removed BIGINT NOT NULL DEFAULT 0,
            duration BIGINT,
            created_at BIGINT NOT NULL,
            PRIMARY KEY (guild_id, case_index)
        )",
        "CREATE INDEX IF NOT EXISTS idx_cases_guild_member
            ON cases (guild_id, member_id, removed, created_at DESC)",
        "CREATE TABLE IF NOT EXISTS tasks (
            id BIGSERIAL PRIMARY KEY,
            execute_at BIGINT NOT NULL,
            guild_id BIGINT NOT NULL,
            action_type TEXT NOT NULL,
            user_id BIGINT NOT NULL
        )",
        "CREATE INDEX IF NOT EXISTS idx_tasks_execute_at
            ON tasks (execute_at)",
        "CREATE INDEX IF NOT EXISTS idx_tasks_lookup
            ON tasks (guild_id, action_type, user_id)",
        "CREATE TABLE IF NOT EXISTS clients (
            application_id BIGINT PRIMARY KEY,
            token TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS guilds (
            guild_id BIGINT PRIMARY KEY,
            data TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS scoreboards (
            guild_id BIGINT NOT NULL,
            period SMALLINT NOT NULL,
            user_id BIGINT NOT NULL,
            score BIGINT NOT NULL DEFAULT 0,
            PRIMARY KEY (guild_id, period, user_id)
        )",
        "CREATE INDEX IF NOT EXISTS idx_scoreboards_rank
            ON scoreboards (guild_id, period, score DESC, user_id)",
        "CREATE TABLE IF NOT EXISTS command_sync (
            guild_id BIGINT PRIMARY KEY,
            bitfield TEXT NOT NULL
        )",
        "CREATE TABLE IF NOT EXISTS message_packs (
            id BIGSERIAL PRIMARY KEY,
            name TEXT NOT NULL,
            data TEXT NOT NULL
        )",
    ];

    for sql in statements {
        sqlx::query(sql).execute(pool).await?;
    }

    Ok(())
}
