use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::message_packs::{MessageKey, guild_data, interaction_user_data};
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use crate::{get_option, get_required_option};
use message_template::context;
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::channel::Message;
use twilight_model::channel::message::MessageType;
use twilight_model::id::Id;
use twilight_model::id::marker::MessageMarker;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    discord_http: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    let channel_id = interaction
        .orginal
        .channel
        .as_ref()
        .ok_or("Missing `channel`")?
        .id;

    let amount = get_required_option!(
        interaction.options.get("amount"),
        CommandOptionValue::Integer
    );

    let author = get_option!(interaction.options.get("author"), CommandOptionValue::User).copied();

    let filter = get_option!(
        interaction.options.get("filter"),
        CommandOptionValue::String
    );

    if !(&2..=&600).contains(&amount) {
        return Err(Error::from("You can clear up to 600 messages"));
    }

    let loops = if amount % 100 != 0 {
        (amount / 100) + 1
    } else {
        amount / 50
    };
    let mut last = None;
    let mut total = 0usize;

    for i in 0..loops {
        let amount = if loops - i == 1 {
            amount - (i * 100)
        } else {
            100
        };

        let mut messages = if let Some(last) = last {
            discord_http
                .channel_messages(channel_id)
                .limit(amount as u16)
                .after(last)
                .await
                .map_err(Error::from)?
                .model()
                .await
                .map_err(Error::from)?
        } else {
            discord_http
                .channel_messages(channel_id)
                .limit(amount as u16)
                .await
                .map_err(Error::from)?
                .model()
                .await
                .map_err(Error::from)?
        };

        last = messages.last().map(|msg| msg.id);

        if let Some(member) = author {
            messages = messages
                .iter()
                .filter(|msg| msg.author.id == member)
                .cloned()
                .collect::<Vec<Message>>();
        }

        if let Some(filter) = filter {
            messages = messages
                .iter()
                .filter(|msg| {
                    match filter.as_str() {
                        "system" => msg.kind != MessageType::Regular,
                        "attachments" => !msg.attachments.is_empty(),
                        "stickers" => !msg.sticker_items.is_empty(),
                        "embeds" => !msg.embeds.is_empty(),
                        _ /*bots*/ => msg.author.bot
                    }
                })
                .cloned()
                .collect::<Vec<Message>>();
        }

        let messages = messages
            .iter()
            .map(|message| message.id)
            .collect::<Vec<Id<MessageMarker>>>();

        if messages.is_empty() {
            continue;
        }
        total += messages.len();

        discord_http
            .delete_messages(channel_id, &messages)
            .await
            .map_err(Error::from)?;
    }

    let guild = guild_data(&context.db, config.guild_id).await;
    let user = interaction_user_data(&interaction.orginal);
    let amount = *amount;
    let template_context = context! {
        "guild": guild,
        "user": user,
        "amount": amount,
        "cleared": total,
    };
    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsClear, &template_context)
            .await?,
        None,
    ))
}
