use std::{fmt, ops::BitOr, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u64)]
pub enum MessageKey {
    CommandsSetup = 1 << 0,
    CommandsClear = 1 << 1,
    CommandsTopAll = 1 << 2,
    CommandsTopMe = 1 << 3,
    CommandsCaseDetails = 1 << 4,
    CommandsCaseLast = 1 << 5,
    CommandsCaseEdit = 1 << 6,
    CommandsCaseRemove = 1 << 7,
    CommandsCaseList = 1 << 8,
    CommandsModerationExecute = 1 << 9,
    CaseNonServer = 1 << 10,
    CaseModerationLog = 1 << 11,
}

impl MessageKey {
    #[allow(dead_code)]
    pub const ALL: u64 = Self::CommandsSetup.bit()
        | Self::CommandsClear.bit()
        | Self::CommandsTopAll.bit()
        | Self::CommandsTopMe.bit()
        | Self::CommandsCaseDetails.bit()
        | Self::CommandsCaseLast.bit()
        | Self::CommandsCaseEdit.bit()
        | Self::CommandsCaseRemove.bit()
        | Self::CommandsCaseList.bit()
        | Self::CommandsModerationExecute.bit()
        | Self::CaseNonServer.bit()
        | Self::CaseModerationLog.bit();

    pub const fn bit(self) -> u64 {
        self as u64
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CommandsSetup => "commands.setup",
            Self::CommandsClear => "commands.clear",
            Self::CommandsTopAll => "commands.top.all",
            Self::CommandsTopMe => "commands.top.me",
            Self::CommandsCaseDetails => "commands.case.details",
            Self::CommandsCaseLast => "commands.case.last",
            Self::CommandsCaseEdit => "commands.case.edit",
            Self::CommandsCaseRemove => "commands.case.remove",
            Self::CommandsCaseList => "commands.case.list",
            Self::CommandsModerationExecute => "commands.moderation.execute",
            Self::CaseNonServer => "case.non-server",
            Self::CaseModerationLog => "case.moderation-log",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "commands.setup" => Some(Self::CommandsSetup),
            "commands.clear" => Some(Self::CommandsClear),
            "commands.top.all" => Some(Self::CommandsTopAll),
            "commands.top.me" => Some(Self::CommandsTopMe),
            "commands.case.details" => Some(Self::CommandsCaseDetails),
            "commands.case.last" => Some(Self::CommandsCaseLast),
            "commands.case.edit" => Some(Self::CommandsCaseEdit),
            "commands.case.remove" => Some(Self::CommandsCaseRemove),
            "commands.case.list" => Some(Self::CommandsCaseList),
            "commands.moderation.execute" => Some(Self::CommandsModerationExecute),
            "case.non-server" => Some(Self::CaseNonServer),
            "case.moderation-log" => Some(Self::CaseModerationLog),
            _ => None,
        }
    }
}

impl fmt::Display for MessageKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MessageKey {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_key(s).ok_or(())
    }
}

impl Serialize for MessageKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for MessageKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        Self::from_key(&key)
            .ok_or_else(|| de::Error::custom(format!("unknown message key '{key}'")))
    }
}

impl BitOr for MessageKey {
    type Output = u64;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.bit() | rhs.bit()
    }
}

impl BitOr<MessageKey> for u64 {
    type Output = u64;

    fn bitor(self, rhs: MessageKey) -> Self::Output {
        self | rhs.bit()
    }
}
