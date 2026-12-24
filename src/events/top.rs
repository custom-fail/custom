use std::sync::Arc;

use crate::context::Context;
use crate::database::scoreboards::ScoreboardPeriod;
use twilight_model::channel::Message;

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

    let periods: &[ScoreboardPeriod] = match (top_config.day, top_config.week) {
        (true, true) => &[ScoreboardPeriod::Day, ScoreboardPeriod::Week],
        (true, false) => &[ScoreboardPeriod::Day],
        (false, true) => &[ScoreboardPeriod::Week],
        (false, false) => &[],
    };

    context
        .db
        .increase_scores(guild_id, periods, author_id, 1)
        .await
        .map_err(|_| ())?;

    Ok(())
}
