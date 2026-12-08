use crate::database::Database;
use crate::utils::errors::Error;
use serde::{Deserialize, Serialize};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, RoleMarker};
use twilight_model::util::ImageHash;

#[derive(Serialize, Deserialize, Debug)]
pub struct PartialGuild {
    pub name: String,
    pub icon: Option<ImageHash>,
    pub roles: Vec<Id<RoleMarker>>,
}

impl Database {
    pub async fn set_guild(
        &self,
        _id: Id<GuildMarker>,
        _guild: PartialGuild,
    ) -> Result<(), Error> {
        todo!("Upsert PartialGuild in database")
    }

    pub async fn get_guild(&self, _id: Id<GuildMarker>) -> Result<PartialGuild, Error> {
        todo!("Fetch PartialGuild from database")
    }

    pub async fn delete_guild(&self, _id: Id<GuildMarker>) -> Result<(), Error> {
        todo!("Delete PartialGuild from database")
    }

    pub async fn guild_exists(&self, _id: Id<GuildMarker>) -> Result<bool, Error> {
        todo!("Check if guild exists in database")
    }

    pub async fn filter_mutual_guilds(
        &self,
        _ids: &[Id<GuildMarker>],
    ) -> Result<Vec<Id<GuildMarker>>, Error> {
        todo!("Batch check which guild IDs exist in database")
    }
}
