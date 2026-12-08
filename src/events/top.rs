use std::sync::Arc;

use twilight_model::channel::Message;
use crate::context::Context;

pub async fn run(
    message: Message,
    context: Arc<Context>
) -> Result<(), ()> {
    if message.author.bot {
        return Err(());
    }

    let guild_id = message.guild_id.ok_or(())?;
    let config = context.db.get_config(guild_id).await.map_err(|_| ())?;
    let top_config = config.top.ok_or(())?;
    let author_id = message.author.id;

    if top_config.week {
        context.db
            .increase(format!("top_week.{guild_id}"), author_id, 1)
            .await
            .map_err(|_| ())?;
    }

    if top_config.day {
        context.db
            .increase(format!("top_day.{guild_id}"), author_id, 1)
            .await
            .map_err(|_| ())?;
    }

    Ok(())
}
