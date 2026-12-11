use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::message_packs::MessageKey;
use crate::message_packs::render::append_rendered_message;
use crate::models::config::GuildConfig;
use crate::{extract, get_option, get_required_option};
use message_template::context;
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    discord_http: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    let member_id =
        *get_required_option!(interaction.options.get("member"), CommandOptionValue::User);

    let case = context
        .db
        .find_last_case(guild_id, member_id)
        .await?
        .ok_or("This user has no cases")?;

    let case_data = case.to_template_data();
    let moderator = case.fetch_moderator_template_data(&discord_http).await;

    let embed_case_data = case_data.clone();
    let embed_moderator = moderator.clone();
    let case_message = config
        .message_packs
        .render_message(MessageKey::CaseModerationLog, move || {
            context! {
                "case": embed_case_data,
                "moderator": embed_moderator,
            }
        })
        .await?;

    let mut response = config
        .message_packs
        .render_message(MessageKey::CommandsCaseLast, move || {
            context! {
                "case": case_data,
                "moderator": moderator,
            }
        })
        .await?;
    append_rendered_message(&mut response, case_message);

    Ok((response, None))
}
