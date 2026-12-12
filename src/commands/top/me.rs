use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::{MessageKey, guild_data, user_data};
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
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
    let discord_user = interaction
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

    let (user_score, raw_position) = context
        .db
        .get_by_user(format!("top_{week_or_day}.{guild_id}"), discord_user.id)
        .await?;

    let leaderboard: Vec<JsonValue> = context
        .db
        .get_all(format!("top_{week_or_day}.{guild_id}"), 3)
        .await?
        .into_iter()
        .enumerate()
        .map(|(index, (user_id, score))| {
            let summary = if raw_position <= (index as u32) {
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
            json!({
                "place": index + 1,
                "user_id": user_id,
                "score": score,
                "summary": summary,
            })
        })
        .collect();

    let user_after_score = if raw_position > 0 {
        context
            .db
            .get_by_position(
                format!("top_{week_or_day}.{guild_id}"),
                (raw_position - 1) as usize,
            )
            .await?
    } else {
        None
    };

    let user_before_score = context
        .db
        .get_by_position(
            format!("top_{week_or_day}.{guild_id}"),
            (raw_position + 1) as usize,
        )
        .await?;

    let guild = guild_data(&context.db, guild_id).await;
    let user = user_data(discord_user);
    let user_position = raw_position + 1;
    let template_context = context! {
        "guild": guild,
        "user": user,
        "week_or_day": week_or_day,
        "leaderboard": leaderboard,
        "user_position": user_position,
        "user_score": user_score,
        "user_after_score": user_after_score,
        "user_before_score": user_before_score,
    };

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsTopMe, &template_context)
            .await?,
        None,
    ))
}
