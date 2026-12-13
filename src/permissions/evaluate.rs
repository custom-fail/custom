use twilight_model::application::command::permissions::{
    CommandPermission, CommandPermissionType,
};
use twilight_model::application::interaction::Interaction;
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, RoleMarker, UserMarker};

pub(super) fn effective_channel_id(interaction: &Interaction) -> Option<Id<ChannelMarker>> {
    if let Some(channel) = &interaction.channel {
        if channel.kind.is_thread() {
            if let Some(parent_id) = channel.parent_id {
                return Some(parent_id);
            }
        }
        return Some(channel.id);
    }

    #[allow(deprecated)]
    interaction.channel_id
}

pub(super) fn all_channels_id(guild_id: Id<GuildMarker>) -> Id<ChannelMarker> {
    Id::new(guild_id.get().saturating_sub(1).max(1))
}

pub(super) fn evaluate_channel_overrides(
    overrides: &[CommandPermission],
    channel_id: Id<ChannelMarker>,
    all_channels_id: Id<ChannelMarker>,
) -> Option<bool> {
    let mut all_channels_permission = None;

    for override_entry in overrides {
        if let CommandPermissionType::Channel(id) = override_entry.id {
            if id == channel_id {
                return Some(override_entry.permission);
            }
            if id == all_channels_id {
                all_channels_permission = Some(override_entry.permission);
            }
        }
    }

    all_channels_permission
}

pub(super) fn evaluate_user_and_role_overrides(
    overrides: &[CommandPermission],
    user_id: Id<UserMarker>,
    roles: &[Id<RoleMarker>],
    everyone_role_id: Id<RoleMarker>,
) -> Option<bool> {
    let mut role_denied = false;
    let mut role_allowed = false;
    let mut everyone_permission = None;

    for override_entry in overrides {
        match override_entry.id {
            CommandPermissionType::User(id) if id == user_id => {
                return Some(override_entry.permission);
            }
            CommandPermissionType::Role(id) if id == everyone_role_id => {
                everyone_permission = Some(override_entry.permission);
            }
            CommandPermissionType::Role(id) if roles.contains(&id) => {
                if override_entry.permission {
                    role_allowed = true;
                } else {
                    role_denied = true;
                }
            }
            _ => {}
        }
    }

    if role_allowed {
        Some(true)
    } else if role_denied {
        Some(false)
    } else {
        everyone_permission
    }
}
