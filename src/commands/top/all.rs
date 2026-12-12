use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::extract;
use crate::message_packs::{MessageKey, guild_data, interaction_user_data};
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

    let week_or_day = interaction
        .command_vec
        .get(1)
        .cloned()
        .ok_or("Invalid command")?;
    if !["week", "day"].contains(&week_or_day.as_str()) {
        return Err(Error::from("Invalid command"));
    }

    let leaderboard: Vec<JsonValue> = context
        .db
        .get_all(format!("top_{week_or_day}.{guild_id}"), 3)
        .await?
        .into_iter()
        .enumerate()
        .map(|(index, (user_id, score))| {
            json!({
                "place": index + 1,
                "user_id": user_id,
                "score": score,
                "summary": JsonValue::Null,
            })
        })
        .collect();

    let guild = guild_data(&context.db, guild_id).await;
    let user = interaction_user_data(&interaction.orginal);
    let template_context = context! {
        "guild": guild,
        "user": user,
        "leaderboard": leaderboard,
        "week_or_day": week_or_day,
    };

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsTopAll, &template_context)
            .await?,
        None,
    ))
}
