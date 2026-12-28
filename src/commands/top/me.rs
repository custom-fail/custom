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
    let user = interaction
        .orginal
        .author()
        .ok_or("Cannot find user information")?;

    let week_or_day = interaction
        .command_vec
        .get(1)
        .cloned()
        .ok_or("Invalid command")?;
    let period = ScoreboardPeriod::from_str(&week_or_day).ok_or("Invalid command")?;

    let (stats, top_entries) = tokio::try_join!(
        context
            .db
            .get_scoreboard_user_stats(guild_id, period, user.id),
        context.db.get_scoreboard_top(guild_id, period, 3),
    )?;

    let leaderboard: Vec<JsonValue> = top_entries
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
        "weekOrDay": week_or_day,
        "leaderboard": leaderboard,
        "userPosition": (stats.position),
        "userScore": (stats.score),
        "userAfterScore": (stats.next_higher_score),
        "userBeforeScore": (stats.next_lower_score),
    }
    .with_interaction(&interaction.orginal, &context.db, guild_id);

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsTopMe, &template_context)
            .await?,
        None,
    ))
}
