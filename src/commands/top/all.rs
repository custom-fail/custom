use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::database::scoreboards::ScoreboardPeriod;
use crate::extract;
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::config::GuildConfig;
use message_template::context;
use serde_json::{Value as JsonValue, json};
use std::sync::Arc;
use twilight_http::Client;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    _: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    let week_or_day = interaction
        .command_vec
        .get(1)
        .cloned()
        .ok_or("Invalid command")?;
    let period = ScoreboardPeriod::from_str(&week_or_day).ok_or("Invalid command")?;

    let leaderboard: Vec<JsonValue> = context
        .db
        .get_scoreboard_top(guild_id, period, 3)
        .await?
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            json!({
                "place": index + 1,
                "userId": entry.user_id,
                "score": entry.score,
            })
        })
        .collect();

    let template_context = context! {
        "leaderboard": leaderboard,
        "weekOrDay": week_or_day,
    }
    .with_interaction(&interaction.orginal, &context.db, guild_id);

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsTopAll, &template_context)
            .await?,
        None,
    ))
}
