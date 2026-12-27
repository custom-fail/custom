use std::sync::Arc;

use serde::{Deserialize, Serialize};
use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};
use warp::{Filter, Reply};

use crate::context::Context;
use crate::database::cases::{CaseFilter, CaseSortOrder};
use crate::models::case::{Case, CaseActionType};
use crate::server::error::{MapErrorIntoInternalRejection, Rejection};
use crate::server::routes::guilds::permissions::verify_guild_permissions;
use crate::server::session::{Authenticator, AuthorizationInformation, Sessions, authorize_user};
use crate::utils::constants::MAX_REASON_LENGTH;
use crate::{response_type, with_value};

type GuildId = Id<GuildMarker>;

const DEFAULT_PAGE: u64 = 1;
const DEFAULT_LIMIT: u64 = 20;
const MAX_LIMIT: u64 = 100;
const REQUIRED_PERMISSIONS: Permissions = Permissions::MANAGE_GUILD;

#[derive(Debug, Deserialize)]
struct EditCaseBody {
    reason: String,
}

#[derive(Debug, Deserialize)]
struct BrowseCasesQuery {
    page: Option<u64>,
    limit: Option<u64>,
    member_id: Option<Id<UserMarker>>,
    moderator_id: Option<Id<UserMarker>>,
    action: Option<u8>,
    include_removed: Option<bool>,
    search: Option<String>,
    sort: Option<String>,
}

#[derive(Serialize)]
struct ActionCountItem {
    action: CaseActionType,
    count: u64,
}

#[derive(Serialize)]
struct BrowseCasesResponse {
    cases: Vec<Case>,
    page: u64,
    limit: u64,
    total: u64,
    pages: u64,
    counts: Vec<ActionCountItem>,
}

pub fn routes(
    context: Arc<Context>,
    authenticator: Arc<Authenticator>,
    sessions: Arc<Sessions>,
) -> response_type!() {
    let with_context = with_value!(context);

    let browse = warp::get()
        .and(warp::path!("guilds" / GuildId / "cases"))
        .and(authorize_user(
            authenticator.to_owned(),
            sessions.to_owned(),
        ))
        .and(warp::query::<BrowseCasesQuery>())
        .and(with_context.clone())
        .and_then(browse_cases);

    let edit = warp::patch()
        .and(warp::path!("guilds" / GuildId / "cases" / i64))
        .and(authorize_user(
            authenticator.to_owned(),
            sessions.to_owned(),
        ))
        .and(warp::body::json::<EditCaseBody>())
        .and(with_context.clone())
        .and_then(edit_case);

    let remove = warp::delete()
        .and(warp::path!("guilds" / GuildId / "cases" / i64))
        .and(authorize_user(authenticator, sessions))
        .and(with_context)
        .and_then(delete_case);

    browse.or(edit).or(remove)
}

fn parse_sort_order(raw: Option<&str>) -> Result<CaseSortOrder, String> {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("newest") | Some("desc") => Ok(CaseSortOrder::Newest),
        Some("oldest") | Some("asc") => Ok(CaseSortOrder::Oldest),
        Some(other) => Err(format!(
            "Invalid sort order '{other}'. Expected 'newest' or 'oldest'"
        )),
    }
}

async fn browse_cases(
    guild_id: GuildId,
    info: Arc<AuthorizationInformation>,
    query: BrowseCasesQuery,
    context: Arc<Context>,
) -> Result<impl Reply, warp::Rejection> {
    let page = query.page.unwrap_or(DEFAULT_PAGE);
    if page == 0 {
        return err!(Rejection::BadRequest("page must be at least 1".to_string()));
    }

    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    if limit == 0 {
        return err!(Rejection::BadRequest("limit must be at least 1".to_string()));
    }
    let limit = limit.min(MAX_LIMIT);

    if let Some(action) = query.action
        && matches!(CaseActionType::from(action), CaseActionType::Unknown(_))
    {
        return err!(Rejection::BadRequest(format!(
            "Invalid action filter '{action}'"
        )));
    }

    let sort = parse_sort_order(query.sort.as_deref())
        .map_err(|msg| reject!(Rejection::BadRequest(msg)))?;

    let search = query
        .search
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    verify_guild_permissions(guild_id, REQUIRED_PERMISSIONS, &info, &context).await?;

    let filter = CaseFilter {
        member_id: query.member_id,
        moderator_id: query.moderator_id,
        action: query.action,
        include_removed: query.include_removed.unwrap_or(false),
        search,
    };

    let cases = context
        .db
        .list_cases(guild_id, &filter, sort, page, limit)
        .await
        .map_rejection()?;

    let action_counts = context
        .db
        .count_cases_by_action(guild_id, &filter)
        .await
        .map_rejection()?;

    let mut total: u64 = 0;
    let counts = action_counts
        .into_iter()
        .map(|item| {
            let count = item.count as u64;
            total += count;
            ActionCountItem {
                action: CaseActionType::from(item.action),
                count,
            }
        })
        .collect();

    let pages = if total == 0 {
        0
    } else {
        total.div_ceil(limit)
    };

    Ok(warp::reply::json(&BrowseCasesResponse {
        cases,
        page,
        limit,
        total,
        pages,
        counts,
    }))
}

async fn edit_case(
    guild_id: GuildId,
    case_index: i64,
    info: Arc<AuthorizationInformation>,
    body: EditCaseBody,
    context: Arc<Context>,
) -> Result<impl Reply, warp::Rejection> {
    if case_index <= 0 {
        return err!(Rejection::BadRequest(
            "case_index must be a positive integer".to_string()
        ));
    }

    if body.reason.trim().is_empty() {
        return err!(Rejection::BadRequest("reason cannot be empty".to_string()));
    }

    if body.reason.len() > MAX_REASON_LENGTH {
        return err!(Rejection::BadRequest(format!(
            "reason must be at most {MAX_REASON_LENGTH} characters"
        )));
    }

    verify_guild_permissions(guild_id, REQUIRED_PERMISSIONS, &info, &context).await?;

    let updated_case = context
        .db
        .update_case_reason(guild_id, case_index, body.reason)
        .await
        .map_rejection()?
        .ok_or_else(|| reject!(Rejection::NotFound(format!("Case #{case_index} not found"))))?;

    Ok(warp::reply::json(&updated_case))
}

async fn delete_case(
    guild_id: GuildId,
    case_index: i64,
    info: Arc<AuthorizationInformation>,
    context: Arc<Context>,
) -> Result<impl Reply, warp::Rejection> {
    if case_index <= 0 {
        return err!(Rejection::BadRequest(
            "case_index must be a positive integer".to_string()
        ));
    }

    verify_guild_permissions(guild_id, REQUIRED_PERMISSIONS, &info, &context).await?;

    let removed_case = context
        .db
        .remove_case(guild_id, case_index)
        .await
        .map_rejection()?
        .ok_or_else(|| reject!(Rejection::NotFound(format!("Case #{case_index} not found"))))?;

    Ok(warp::reply::json(&removed_case))
}
