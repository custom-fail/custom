use crate::database::Database;
use crate::models::case::Case;
use crate::utils::errors::Error;
use std::sync::Arc;
use twilight_model::channel::message::Embed;
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, UserMarker};

pub struct ActionCount {
    pub action: u8,
    pub count: usize,
}

impl Database {
    pub async fn create_case(
        &self,
        _discord_http: Arc<twilight_http::Client>,
        _case: Case,
        _case_embed: Embed,
        _dm_case: Option<Id<UserMarker>>,
        _logs: Option<Id<ChannelMarker>>,
    ) -> Result<(), Error> {
        todo!("Insert case and send log/DM embeds")
    }

    pub async fn get_next_case_index(&self, _guild_id: Id<GuildMarker>) -> Result<u64, Error> {
        todo!("Get next case index for guild")
    }

    pub async fn find_case(
        &self,
        _guild_id: Id<GuildMarker>,
        _case_index: i64,
        _removed: bool,
    ) -> Result<Option<Case>, Error> {
        todo!("Find single case by guild_id, index, and removed flag")
    }

    pub async fn find_last_case(
        &self,
        _guild_id: Id<GuildMarker>,
        _member_id: Id<UserMarker>,
    ) -> Result<Option<Case>, Error> {
        todo!("Find most recent non-removed case for member in guild")
    }

    pub async fn list_cases(
        &self,
        _guild_id: Id<GuildMarker>,
        _member_id: Id<UserMarker>,
        _action_type: Option<u8>,
        _page: u64,
        _limit: u64,
    ) -> Result<Vec<Case>, Error> {
        todo!("List paginated non-removed cases for member in guild")
    }

    pub async fn count_cases_by_action(
        &self,
        _guild_id: Id<GuildMarker>,
        _member_id: Id<UserMarker>,
        _action_type: Option<u8>,
    ) -> Result<Vec<ActionCount>, Error> {
        todo!("Count non-removed cases grouped by action type")
    }

    pub async fn update_case_reason(
        &self,
        _guild_id: Id<GuildMarker>,
        _case_index: i64,
        _reason: String,
    ) -> Result<(), Error> {
        todo!("Update reason on non-removed case")
    }

    pub async fn remove_case(
        &self,
        _guild_id: Id<GuildMarker>,
        _case_index: i64,
    ) -> Result<Option<Case>, Error> {
        todo!("Mark case as removed and return it")
    }
}
