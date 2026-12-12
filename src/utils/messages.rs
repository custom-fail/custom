use crate::utils::errors::Error;
use twilight_model::channel::message::MessageFlags;
use twilight_model::http::interaction::InteractionResponseData;
use twilight_model::id::Id;
use twilight_model::id::marker::ChannelMarker;

pub async fn send_rendered_message(
    discord_http: &twilight_http::Client,
    channel_id: Id<ChannelMarker>,
    message: &InteractionResponseData,
) -> Result<(), Error> {
    let mut request = discord_http.create_message(channel_id);

    if let Some(allowed_mentions) = &message.allowed_mentions {
        request = request.allowed_mentions(Some(allowed_mentions));
    }
    if let Some(flags) = message.flags {
        let channel_flags = flags - MessageFlags::EPHEMERAL;
        if !channel_flags.is_empty() {
            request = request.flags(channel_flags);
        }
    }
    if let Some(content) = &message.content {
        request = request.content(content);
    }
    if let Some(embeds) = &message.embeds {
        request = request.embeds(embeds);
    }
    if let Some(components) = &message.components {
        request = request.components(components);
    }

    request
        .await
        .map_err(Error::from)?
        .model()
        .await
        .map_err(Error::from)?;

    Ok(())
}
