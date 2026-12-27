use crate::all_macro;
use serde::{Deserialize, Serialize};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

all_macro!(
    cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ));
    use humantime::format_duration;
    use serde_json::Value;
    use serde_json::json;
    use std::time::Duration;
);

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Case {
    pub moderator_id: Id<UserMarker>,
    pub created_at: i64,
    pub guild_id: Id<GuildMarker>,
    pub member_id: Id<UserMarker>,
    pub action: CaseActionType,
    pub reason: Option<String>,
    pub removed: bool,
    pub duration: Option<i64>,
    pub index: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(from = "u8", into = "u8")]
pub enum CaseActionType {
    Warn,
    Mute,
    Unmute,
    Ban,
    Unban,
    Kick,
    Timeout,
    Unknown(u8),
}

impl From<u8> for CaseActionType {
    fn from(action_type: u8) -> Self {
        match action_type {
            1 => CaseActionType::Warn,
            2 => CaseActionType::Mute,
            3 => CaseActionType::Unmute,
            4 => CaseActionType::Ban,
            5 => CaseActionType::Unban,
            6 => CaseActionType::Kick,
            7 => CaseActionType::Timeout,
            _ => CaseActionType::Unknown(action_type),
        }
    }
}

impl From<CaseActionType> for u8 {
    fn from(action_type: CaseActionType) -> Self {
        match action_type {
            CaseActionType::Warn => 1,
            CaseActionType::Mute => 2,
            CaseActionType::Unmute => 3,
            CaseActionType::Ban => 4,
            CaseActionType::Unban => 5,
            CaseActionType::Kick => 6,
            CaseActionType::Timeout => 7,
            CaseActionType::Unknown(action_type) => action_type,
        }
    }
}

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
impl Case {
    pub fn to_template_data(&self) -> Value {
        json!({
            "index": self.index,
            "guildId": self.guild_id,
            "memberId": self.member_id,
            "moderatorId": self.moderator_id,
            "action": format!("{:?}", self.action),
            "reason": self.reason,
            "duration": self.duration.map(|d| format_duration(Duration::from_secs(d as u64)).to_string()),
            "createdAt": self.created_at,
            "createdAtSecs": self.created_at / 1000,
            "removed": self.removed,
        })
    }
}
