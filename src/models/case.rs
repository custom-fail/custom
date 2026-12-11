use crate::database::Database;
use crate::utils::avatars::{DEFAULT_AVATAR, get_avatar_url, get_guild_icon_url};
use crate::utils::errors::Error;
use humantime::format_duration;
use serde::{Deserialize, Serialize};
use std::time::Duration as StdDuration;
use twilight_http::Client;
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

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CaseTemplateData {
    pub index: u16,
    pub guild_id: Id<GuildMarker>,
    pub member_id: Id<UserMarker>,
    pub moderator_id: Id<UserMarker>,
    pub action: String,
    pub reason: String,
    pub duration: Option<String>,
    pub created_at: i64,
    pub created_at_secs: i64,
    pub removed: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModeratorTemplateData {
    pub id: Id<UserMarker>,
    pub name: String,
    pub avatar: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GuildTemplateData {
    pub id: Id<GuildMarker>,
    pub name: String,
    pub icon: String,
}

impl Case {
    pub fn to_template_data(&self) -> CaseTemplateData {
        CaseTemplateData {
            index: self.index,
            guild_id: self.guild_id,
            member_id: self.member_id,
            moderator_id: self.moderator_id,
            action: format!("{:?}", self.action),
            reason: self.reason.clone().unwrap_or_else(|| "None".to_string()),
            duration: self.duration.map(|duration| {
                format_duration(StdDuration::from_secs(duration as u64)).to_string()
            }),
            created_at: self.created_at,
            created_at_secs: self.created_at / 1000,
            removed: self.removed,
        }
    }

    pub async fn fetch_guild_template_data(
        &self,
        db: &Database,
    ) -> Result<GuildTemplateData, Error> {
        let guild = db.get_guild(self.guild_id).await?;
        let icon = get_guild_icon_url(guild.icon, self.guild_id);
        Ok(GuildTemplateData {
            id: self.guild_id,
            name: guild.name,
            icon,
        })
    }

    pub async fn fetch_moderator_template_data(
        &self,
        discord_http: &Client,
    ) -> ModeratorTemplateData {
        let moderator = match discord_http.user(self.moderator_id).await {
            Ok(moderator) => moderator.model().await.ok(),
            Err(_) => None,
        };

        moderator
            .map(|moderator| ModeratorTemplateData {
                id: moderator.id,
                name: if moderator.discriminator == 0 {
                    format!("{} {}", moderator.name, moderator.id)
                } else {
                    format!(
                        "{}#{:04} {}",
                        moderator.name, moderator.discriminator, moderator.id
                    )
                },
                avatar: get_avatar_url(moderator.avatar, moderator.id),
            })
            .unwrap_or_else(|| ModeratorTemplateData {
                id: self.moderator_id,
                name: "Unknown#0000".to_string(),
                avatar: DEFAULT_AVATAR.to_string(),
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
