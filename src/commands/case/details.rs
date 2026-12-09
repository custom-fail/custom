use crate::commands::ResponseData;
use crate::commands::context::InteractionContext;
use crate::context::Context;
use crate::models::config::GuildConfig;
use crate::utils::embeds::interaction_response_data_from_embed;
use crate::{extract, get_option, get_required_option};
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    discord_http: Arc<Client>,
    _: GuildConfig,
) -> ResponseData {
    extract!(interaction.orginal, guild_id);

    let case_index = *get_required_option!(
        interaction.options.get("number"),
        CommandOptionValue::Integer
    );

    let case = context
        .db
        .find_case(guild_id, case_index, false)
        .await?
        .ok_or("Cannot find case with selected id")?;

    Ok((
        interaction_response_data_from_embed(case.to_embed(discord_http).await?, false),
        None,
    ))
}
