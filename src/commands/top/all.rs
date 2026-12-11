use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::MessageKey;
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use message_template::context;
use serde::Serialize;
use std::sync::Arc;
use twilight_http::Client;

const PLACES_EMOTES: [&str; 3] = [":first_place:", ":second_place:", ":third_place:"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaderboardEntry {
    place: usize,
    emote: &'static str,
    user_id: String,
    score: u32,
}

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
    if !["week", "day"].contains(&week_or_day.as_str()) {
        return Err(Error::from("Invalid command"));
    }

    let leaderboard: Vec<LeaderboardEntry> = context
        .db
        .get_all(format!("top_{week_or_day}.{guild_id}"), 3)
        .await?
        .into_iter()
        .enumerate()
        .map(|(index, (user_id, score))| LeaderboardEntry {
            place: index + 1,
            emote: PLACES_EMOTES.get(index).copied().unwrap_or(""),
            user_id,
            score,
        })
        .collect();

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsTopAll, move || {
                context! {
                    "leaderboard": leaderboard,
                    "weekOrDay": week_or_day,
                }
            })
            .await?,
        None,
    ))
}
