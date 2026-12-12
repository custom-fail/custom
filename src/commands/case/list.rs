use crate::commands::ResponseData;
use crate::commands::context::{InteractionContext, InteractionHelpers};
use crate::context::Context;
use crate::message_packs::render::ComponentBindings;
use crate::message_packs::{MessageKey, guild_data, unknown_user_data, user_data};
use crate::models::config::GuildConfig;
use crate::utils::errors::Error;
use crate::{extract, get_option, get_required_option};
use message_template::context;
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
    _: Arc<Client>,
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

    extract!(interaction.orginal, guild_id, member);
    extract!(member, user);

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

    let case_list = context
        .db
        .list_cases(guild_id, *member_id, action_type, page, 6)
        .await?;

    if case_list.is_empty() {
        return Err(Error::from("This user has no cases"));
    }

    let counts = context
        .db
        .count_cases_by_action(guild_id, *member_id, action_type)
        .await?;

    let mut total = 0;
    let mut footer = vec![];

    for result in counts {
        if let Some(action_type) = action_type {
            if action_type == result.action {
                total += result.count;
            }
        } else {
            total += result.count
        }

        footer.push(format!(
            "{}: {}",
            match result.action {
                7 => "Mutes",
                1 => "Warns",
                4 => "Bans",
                6 => "Kicks",
                _ => "???",
            },
            result.count
        ));
    }

    let target = resolved_target
        .as_ref()
        .map(user_data)
        .unwrap_or_else(|| unknown_user_data(*member_id));
    let invoker = user_data(&user);
    let guild = guild_data(&context.db, guild_id).await;

    let fields: Vec<_> = case_list.iter().map(|case| case.to_field()).collect();
    let cases_data: Vec<_> = case_list
        .into_iter()
        .map(|case| case.to_template_data())
        .collect();
    let footer_text = footer.join(" | ");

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
            custom_id: format!("a:{}:cl:{member_id}", user.id),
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

    let bindings = ComponentBindings::new().slot("pagination", pagination_row.clone());

    let template_context = context! {
        "guild": guild,
        "user": invoker,
        "target": target,
        "cases": cases_data,
        "footer": footer_text,
        "page": page,
        "pages": pages,
        "total": total,
    };

    let mut response = config
        .message_packs
        .render_message_with_bindings(MessageKey::CommandsCaseList, bindings, &template_context)
        .await?;

    if let Some(embed) = response.embeds.as_mut().and_then(|e| e.first_mut()) {
        embed.fields.extend(fields);
        response.components = Some(vec![pagination_row]);
    }

    Ok((response, None))
}
