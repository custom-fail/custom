use std::{fmt, str::ParseBoolError};

use super::super::MessageKey;

#[derive(Debug)]
pub enum RenderErrorKind {
    Template(String),
    InvalidMessage(MessageKey),
    CyclicInclude(MessageKey),
    BoolConversion(ParseBoolError),
    MissingButtonBinding(String),
    InvalidButtonConfiguration(String),
    InvalidEmojiId(String),
}

#[derive(Debug)]
pub struct RenderError(pub RenderErrorKind);

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            RenderErrorKind::Template(err) => write!(f, "{err}"),
            RenderErrorKind::InvalidMessage(name) => {
                write!(f, "Cannot find matching message for {name}")
            }
            RenderErrorKind::CyclicInclude(name) => {
                write!(f, "Cyclic message include detected for {name}")
            }
            RenderErrorKind::BoolConversion(output) => {
                write!(f, "{output} while converting to boolean")
            }
            RenderErrorKind::MissingButtonBinding(action) => {
                write!(f, "Missing bound custom_id for button action '{action}'")
            }
            RenderErrorKind::InvalidButtonConfiguration(msg) => write!(f, "{msg}"),
            RenderErrorKind::InvalidEmojiId(id) => write!(f, "Invalid custom emoji id '{id}'"),
        }
    }
}

impl std::error::Error for RenderError {}
