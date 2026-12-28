use super::evaluate::{
    all_channels_id, effective_channel_id, evaluate_channel_overrides,
    evaluate_user_and_role_overrides,
};
use crate::utils::errors::Error;
use std::collections::HashMap;
use twilight_model::application::command::permissions::{
    CommandPermission, GuildCommandPermissions,
};
use twilight_model::application::command::{Command, CommandType};
use twilight_model::application::interaction::Interaction;
use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::{
    ApplicationMarker, ChannelMarker, CommandMarker, GuildMarker, RoleMarker, UserMarker,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct CommandInfo {
    id: Id<CommandMarker>,
    default_member_permissions: Option<Permissions>,
}

#[derive(Clone, Debug)]
pub(super) struct GuildPermissions {
    guild_id: Id<GuildMarker>,
    pub(super) commands: HashMap<(CommandType, String), CommandInfo>,
    pub(super) application_permissions: Option<Vec<CommandPermission>>,
    pub(super) command_permissions: HashMap<Id<CommandMarker>, Vec<CommandPermission>>,
}

impl GuildPermissions {
    pub(super) fn new(
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        commands: Vec<Command>,
        all_permissions: Vec<GuildCommandPermissions>,
    ) -> Self {
        let mut application_permissions = None;
        let mut command_permissions = HashMap::new();

        for entry in all_permissions {
            if entry.permissions.is_empty() {
                continue;
            }

            if entry.id.get() == application_id.get() {
                application_permissions = Some(entry.permissions);
            } else {
                command_permissions.insert(entry.id, entry.permissions);
            }
        }

        Self {
            guild_id,
            commands: build_commands_map(commands),
            application_permissions,
            command_permissions,
        }
    }

    pub(super) fn can_use_any_interaction(
        &self,
        interaction: &Interaction,
        commands: &[(CommandType, &str)],
    ) -> Result<bool, Error> {
        let member = interaction
            .member
            .as_ref()
            .ok_or("Missing member in interaction")?;
        let user_id = member
            .user
            .as_ref()
            .map(|user| user.id)
            .or_else(|| interaction.user.as_ref().map(|user| user.id))
            .ok_or("Missing user in interaction")?;
        let member_permissions = member
            .permissions
            .ok_or("Missing member permissions in interaction")?;
        let channel_id = effective_channel_id(interaction);

        Ok(commands.iter().any(|&(kind, name)| {
            self.can_use(
                user_id,
                &member.roles,
                member_permissions,
                channel_id,
                name,
                kind,
            )
        }))
    }

    fn can_use(
        &self,
        user_id: Id<UserMarker>,
        roles: &[Id<RoleMarker>],
        member_permissions: Permissions,
        channel_id: Option<Id<ChannelMarker>>,
        name: &str,
        kind: CommandType,
    ) -> bool {
        let lookup_name = if kind == CommandType::ChatInput {
            name.split_whitespace().next().unwrap_or(name)
        } else {
            name
        }
        .to_lowercase();

        let Some(command) = self.commands.get(&(kind, lookup_name)) else {
            return false;
        };

        if member_permissions.contains(Permissions::ADMINISTRATOR) {
            return true;
        }

        let application_overrides = self.application_permissions.as_deref();
        let command_overrides = self.command_permissions.get(&command.id).map(Vec::as_slice);

        if let Some(channel_id) = channel_id {
            let all_channels = all_channels_id(self.guild_id);
            let channel_allowed = command_overrides
                .and_then(|overrides| {
                    evaluate_channel_overrides(overrides, channel_id, all_channels)
                })
                .or_else(|| {
                    application_overrides.and_then(|overrides| {
                        evaluate_channel_overrides(overrides, channel_id, all_channels)
                    })
                })
                .unwrap_or(true);

            if !channel_allowed {
                return false;
            }
        }

        let everyone_role_id: Id<RoleMarker> = self.guild_id.cast();

        if let Some(allowed) = command_overrides.and_then(|overrides| {
            evaluate_user_and_role_overrides(overrides, user_id, roles, everyone_role_id)
        }) {
            return allowed;
        }

        if let Some(false) = application_overrides.and_then(|overrides| {
            evaluate_user_and_role_overrides(overrides, user_id, roles, everyone_role_id)
        }) {
            return false;
        }

        match command.default_member_permissions {
            None => true,
            Some(default_permissions) if default_permissions.is_empty() => false,
            Some(default_permissions) => member_permissions.contains(default_permissions),
        }
    }
}

pub(super) fn build_commands_map(
    commands: Vec<Command>,
) -> HashMap<(CommandType, String), CommandInfo> {
    commands
        .into_iter()
        .filter_map(|command| {
            let id = command.id?;
            Some((
                (command.kind, command.name.to_lowercase()),
                CommandInfo {
                    id,
                    default_member_permissions: command.default_member_permissions,
                },
            ))
        })
        .collect()
}
