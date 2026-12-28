use std::sync::Arc;

use twilight_model::guild::Permissions;
use warp::Filter;

use crate::context::Context;
use crate::response_type;
use crate::server::session::{Authenticator, Sessions};

pub mod edit;
pub mod list;
pub mod remove;

pub(super) const REQUIRED_READ_PERMISSIONS: Permissions = Permissions::MANAGE_GUILD;
pub(super) const REQUIRED_WRITE_PERMISSIONS: Permissions = Permissions::ADMINISTRATOR;

pub fn routes(
    context: Arc<Context>,
    authenticator: Arc<Authenticator>,
    sessions: Arc<Sessions>,
) -> response_type!() {
    list::run(
        context.to_owned(),
        authenticator.to_owned(),
        sessions.to_owned(),
    )
    .or(edit::run(
        context.to_owned(),
        authenticator.to_owned(),
        sessions.to_owned(),
    ))
    .or(remove::run(context, authenticator, sessions))
}
