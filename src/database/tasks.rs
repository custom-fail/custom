use crate::database::Database;
use crate::models::task::{Task, TaskAction};
use crate::utils::errors::Error;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

impl Database {
    pub async fn create_task(&self, _task: Task) -> Result<(), Error> {
        todo!("Insert scheduled task")
    }

    #[cfg(feature = "tasks")]
    pub async fn get_and_delete_future_tasks(&self, _after_ms: u64) -> Result<Vec<Task>, Error> {
        todo!("Fetch and atomically delete tasks due within after_ms")
    }

    pub async fn find_task(
        &self,
        _guild_id: Id<GuildMarker>,
        _action: TaskAction,
    ) -> Result<Option<Task>, Error> {
        todo!("Find scheduled task by guild_id and action")
    }

    pub async fn delete_task(
        &self,
        _guild_id: Id<GuildMarker>,
        _action: TaskAction,
    ) -> Result<(), Error> {
        todo!("Delete scheduled task by guild_id and action")
    }
}
