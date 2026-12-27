use crate::commands::ResponseData;
use crate::commands::context::{InteractionContext, InteractionHelpers};
use crate::context::Context;
use crate::database::cases::{CaseFilter, CaseSortOrder};
use crate::message_packs::{MessageContextExt, MessageKey};
use crate::models::case::CaseActionType;
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use crate::{extract, get_option, get_required_option};
use message_template::context;
use serde_json::json;
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::channel::message::Component;
use twilight_model::channel::message::component::{
    ActionRow, SelectMenu, SelectMenuOption, SelectMenuType,
};

pub async fn run(
    interaction: InteractionContext,
    context: Arc<Context>,
    discord_http: Arc<Client>,
    config: GuildConfig,
) -> ResponseData {
    let member_id =
        get_required_option!(interaction.options.get("member"), CommandOptionValue::User);

    let page = u64::try_from(
        get_option!(interaction.options.get("page"), CommandOptionValue::Integer)
            .copied()
            .unwrap_or(1),
    )
    .map_err(|_| "Page must be u64")?;

    let resolved_target = interaction
        .orginal
        .resolved()
        .and_then(|resolved| resolved.users.get(member_id))
        .cloned();

    extract!(interaction.orginal, guild_id);
    let user_id = interaction.orginal.author_id().ok_or("Missing `user`")?;

    let action_type = match interaction.options.get("type") {
        Some(CommandOptionValue::String(value)) => Some(match value.as_str() {
            "mutes" => 7,
            "warns" => 1,
            "bans" => 4,
            "kicks" => 6,
            _ => 0,
        }),
        _ => None,
    };

    let filter = CaseFilter {
        member_id: Some(*member_id),
        action: action_type,
        ..Default::default()
    };

    let case_list = context
        .db
        .list_cases(guild_id, &filter, CaseSortOrder::Newest, page, 6)
        .await?;

    if case_list.is_empty() {
        return Err(Error::from("This user has no cases"));
    }

    let counts = context
        .db
        .count_cases_by_action(guild_id, &filter)
        .await?;

    let mut total = 0;
    let mut counts_data = Vec::with_capacity(counts.len());

    for result in counts {
        if let Some(action_type) = action_type {
            if action_type == result.action {
                total += result.count;
            }
        } else {
            total += result.count;
        }

        counts_data.push(json!({
            "action": format!("{:?}", CaseActionType::from(result.action)),
            "count": result.count,
        }));
    }

    let cases_data: Vec<_> = case_list
        .into_iter()
        .map(|case| case.to_template_data())
        .collect();
    let cases_count = cases_data.len();

    let pages = if total % 6 == 0 {
        total / 6
    } else {
        total / 6 + 1
    };

    let mut result = vec![];
    for page in 1..(if pages + 1 > 25 { 25 } else { pages + 1 }) {
        result.push(SelectMenuOption {
            default: false,
            description: None,
            emoji: None,
            label: format!("Page {page}"),
            value: page.to_string(),
        });
    }

    let pagination_row = Component::ActionRow(ActionRow {
        id: None,
        components: vec![Component::SelectMenu(SelectMenu {
            id: None,
            channel_types: None,
            custom_id: format!("a:{}:cl:{member_id}", user_id),
            default_values: None,
            disabled: false,
            kind: SelectMenuType::Text,
            max_values: Some(1),
            min_values: Some(1),
            options: Some(result),
            placeholder: None,
            required: None,
        })],
    });

    let template_context = context! {
        "cases": cases_data,
        "casesCount": cases_count,
        "counts": counts_data,
        "page": page,
        "pages": pages,
        "total": total,
    }
    .with_interaction(&interaction.orginal, &context.db, guild_id)
    .with_member(*member_id, resolved_target.as_ref(), &discord_http);

    Ok((
        config
            .message_packs
            .render_message(MessageKey::CommandsCaseList, &template_context)
            .slot("pagination", pagination_row)
            .await?,
        None,
    ))
}
