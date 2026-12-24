/// Gives mute role after rejoin
pub mod mutes {
    use std::sync::Arc;
    use twilight_model::gateway::payload::incoming::MemberAdd;
    use crate::context::Context;
    use crate::models::task::TaskAction;

    pub async fn run(
        member: Box<MemberAdd>,
        discord_http: Arc<twilight_http::Client>,
        context: Arc<Context>
    ) -> Result<(), ()> {
        let config = context.db.get_config(member.guild_id).await.map_err(|_| ())?;
        let mute_role = config.moderation.ok_or(())?.mute_role.ok_or(())?;

        let task = context
            .db
            .find_task(config.guild_id, TaskAction::RemoveMuteRole(member.user.id))
            .await
            .map_err(|_| ())?;

        if task.is_none() { return Ok(()) }

        let mut roles = member.roles.to_owned();
        roles.push(mute_role);

        discord_http.update_guild_member(config.guild_id, member.user.id)
            .roles(&roles).await.map_err(|_| ())?;
        Ok(())
    }
}

/// Remove task after unban
pub mod bans {
    use twilight_model::gateway::payload::incoming::BanRemove;
    use crate::database::Database;
    use crate::models::task::TaskAction;

    pub async fn run(event: BanRemove, db: &Database) -> Result<(), ()> {
        db.delete_task(event.guild_id, TaskAction::RemoveBan(event.user.id))
            .await
            .map_err(|_| ())?;
        Ok(())
    }
}