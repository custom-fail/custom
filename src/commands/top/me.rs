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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TopMeLeaderboardEntry {
    place: usize,
    user_id: String,
    score: u32,
    summary: String,
}

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    _: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);
    let user = interaction
        .orginal
        .member
        .as_ref()
        .and_then(|member| member.user.as_ref())
        .or(interaction.orginal.user.as_ref())
        .ok_or("Cannot find user information")?;

    let week_or_day = interaction
        .command_vec
        .get(1)
        .cloned()
        .ok_or("Invalid command")?;
    if !["week", "day"].contains(&week_or_day.as_str()) {
        return Err(Error::from("Invalid command"));
    }

    let (user_score, user_position) = context
        .db
        .get_by_user(format!("top_{week_or_day}.{guild_id}"), user.id)
        .await?;

    let leaderboard: Vec<TopMeLeaderboardEntry> = context
        .db
        .get_all(format!("top_{week_or_day}.{guild_id}"), 3)
        .await?
        .into_iter()
        .enumerate()
        .map(|(index, (user_id, score))| {
            let summary = if user_position <= (index as u32) {
                format!(
                    "You are **{}** messages behind **{}** place",
                    user_score.saturating_sub(score),
                    index + 1
                )
            } else {
                format!(
                    "You need **{}** messages to be **{}**",
                    score.saturating_sub(user_score),
                    index + 1
                )
            };
            TopMeLeaderboardEntry {
                place: index + 1,
                user_id,
                score,
                summary,
            }
        })
        .collect();

    let user_after = if user_position > 0 {
        context
            .db
            .get_by_position(
                format!("top_{week_or_day}.{guild_id}"),
                (user_position - 1) as usize,
            )
            .await?
    } else {
        None
    };

    let user_before = context
        .db
        .get_by_position(
            format!("top_{week_or_day}.{guild_id}"),
            (user_position + 1) as usize,
        )
        .await?;

    let user_id = user.id;
    let user_name = user.name.clone();
    let user_discriminator = user.discriminator;
    let user_tag = if user_discriminator == 0 {
        user_name.clone()
    } else {
        format!("{user_name}#{user_discriminator:04}")
    };

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsTopMe, move || {
                context! {
                    "user": {
                        "id": user_id,
                        "name": user_name,
                        "discriminator": user_discriminator,
                        "tag": user_tag,
                    },
                    "weekOrDay": week_or_day,
                    "leaderboard": leaderboard,
                    "userPosition": user_position,
                    "userScore": user_score,
                    "userAfter": user_after,
                    "userBefore": user_before,
                }
            })
            .await?,
        None,
    ))
}
