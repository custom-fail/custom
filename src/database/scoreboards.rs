use crate::database::Database;
use crate::utils::errors::Error;
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

impl Database {
    pub async fn get_by_position(
        &self,
        _path: String,
        _position: usize,
    ) -> Result<Option<u32>, Error> {
        todo!("Get score at 1-based position in scoreboard")
    }

    pub async fn get_by_user(
        &self,
        _path: String,
        _user_id: Id<UserMarker>,
    ) -> Result<(u32, u32), Error> {
        todo!("Get (score, 0-based rank) for user in scoreboard")
    }

    pub async fn get_all(
        &self,
        _path: String,
        _limit: isize,
    ) -> Result<Vec<(String, u32)>, Error> {
        todo!("Get top N (user_id, score) entries in scoreboard")
    }

    pub async fn increase(
        &self,
        _path: String,
        _user_id: Id<UserMarker>,
        _count: u8,
    ) -> Result<(), Error> {
        todo!("Increment user score in scoreboard")
    }
}
