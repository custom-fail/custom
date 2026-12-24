use serde::{Deserialize, Serialize};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

#[derive(Serialize, Deserialize)]
pub struct Task {
    pub execute_at: i64,
    pub guild_id: Id<GuildMarker>,
    pub action: TaskAction,
}

#[derive(Serialize, Deserialize)]
pub enum TaskAction {
    RemoveMuteRole(Id<UserMarker>),
    RemoveBan(Id<UserMarker>),
}
