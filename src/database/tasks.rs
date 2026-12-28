use crate::all_macro;
use crate::database::Database;
use crate::models::task::{Task, TaskAction};
use crate::utils::errors::Error;
#[cfg(feature = "tasks")]
use jiff::Timestamp;
#[cfg(any(feature = "gateway", feature = "custom-clients"))]
use twilight_model::id::marker::GuildMarker;
all_macro!(
    cfg(any(feature = "gateway", feature = "custom-clients", feature = "tasks"));
    use crate::database::DbRow;
    use sqlx::Row;
    use twilight_model::id::Id;
);

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
fn task_action_parts(action: &TaskAction) -> (&'static str, i64) {
    match action {
        TaskAction::RemoveMuteRole(user_id) => ("RemoveMuteRole", user_id.get() as i64),
        TaskAction::RemoveBan(user_id) => ("RemoveBan", user_id.get() as i64),
    }
}

#[cfg(any(feature = "gateway", feature = "custom-clients", feature = "tasks"))]
fn row_to_task(row: DbRow) -> Result<Task, sqlx::Error> {
    let execute_at: i64 = row.try_get("execute_at")?;
    let guild_id: i64 = row.try_get("guild_id")?;
    let action_type: String = row.try_get("action_type")?;
    let user_id: i64 = row.try_get("user_id")?;

    let user_id = Id::new(user_id as u64);
    let action = match action_type.as_str() {
        "RemoveMuteRole" => TaskAction::RemoveMuteRole(user_id),
        "RemoveBan" => TaskAction::RemoveBan(user_id),
        other => {
            return Err(sqlx::Error::Decode(
                format!("Unknown task action type: {other}").into(),
            ));
        }
    };

    Ok(Task {
        execute_at,
        guild_id: Id::new(guild_id as u64),
        action,
    })
}

impl Database {
    #[cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ))]
    pub async fn create_task(&self, task: Task) -> Result<(), Error> {
        let (action_type, user_id) = task_action_parts(&task.action);

        sqlx::query(
            "INSERT INTO tasks (execute_at, guild_id, action_type, user_id)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(task.execute_at)
        .bind(task.guild_id.get() as i64)
        .bind(action_type)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    #[cfg(feature = "tasks")]
    pub async fn get_and_delete_future_tasks(&self, after_ms: u64) -> Result<Vec<Task>, Error> {
        let cutoff = Timestamp::now().as_millisecond() + after_ms as i64;

        let rows = sqlx::query(
            "DELETE FROM tasks
             WHERE execute_at < $1
             RETURNING execute_at, guild_id, action_type, user_id",
        )
        .bind(cutoff)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(row_to_task)
            .collect::<Result<Vec<_>, _>>()
            .map_err(Error::from)
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn find_task(
        &self,
        guild_id: Id<GuildMarker>,
        action: TaskAction,
    ) -> Result<Option<Task>, Error> {
        let (action_type, user_id) = task_action_parts(&action);

        let row = sqlx::query(
            "SELECT execute_at, guild_id, action_type, user_id
             FROM tasks
             WHERE guild_id = $1 AND action_type = $2 AND user_id = $3
             LIMIT 1",
        )
        .bind(guild_id.get() as i64)
        .bind(action_type)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_task).transpose().map_err(Error::from)
    }

    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub async fn delete_task(
        &self,
        guild_id: Id<GuildMarker>,
        action: TaskAction,
    ) -> Result<(), Error> {
        let (action_type, user_id) = task_action_parts(&action);

        sqlx::query(
            "DELETE FROM tasks
             WHERE id = (
                 SELECT id FROM tasks
                 WHERE guild_id = $1 AND action_type = $2 AND user_id = $3
                 LIMIT 1
             )",
        )
        .bind(guild_id.get() as i64)
        .bind(action_type)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
