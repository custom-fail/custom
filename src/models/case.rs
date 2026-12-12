use humantime::format_duration;
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};
use std::time::Duration as StdDuration;
use twilight_model::channel::message::embed::EmbedField;
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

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

impl Case {
    pub fn to_template_data(&self) -> JsonValue {
        json!({
            "index": self.index,
            "guild_id": self.guild_id,
            "member_id": self.member_id,
            "moderator_id": self.moderator_id,
            "action": format!("{:?}", self.action),
            "reason": self.reason.as_deref().unwrap_or("None"),
            "duration": self.duration.map(|d| format_duration(StdDuration::from_secs(d as u64)).to_string()),
            "created_at": self.created_at,
            "created_at_secs": self.created_at / 1000,
            "removed": self.removed,
        })
    }

    pub fn to_field(&self) -> EmbedField {
        let reason = self.reason.to_owned().unwrap_or_else(|| "None".to_string());
        EmbedField {
            inline: false,
            name: format!("**Case #{} - {:?}**", self.index, self.action),
            value: reason,
        }
    }
}
