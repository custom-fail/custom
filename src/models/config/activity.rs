use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Top {
    pub week: bool,
    pub day: bool,
    pub webhook_url: String,
}
