use std::sync::Arc;

use message_template::{Context as TemplateContext, Value as TemplateValue};
use serde_json::{Value as JsonValue, json};
use tokio::sync::OnceCell;
use twilight_http::Client;
use twilight_model::{
    application::interaction::Interaction,
    id::{
        Id,
        marker::{GuildMarker, UserMarker},
    },
    user::User,
};

use crate::{
    commands::context::InteractionHelpers,
    database::Database,
    models::case::Case,
    utils::avatars::{DEFAULT_AVATAR, get_avatar_url, get_guild_icon_url},
};

fn user_to_value(user: &User) -> JsonValue {
    json!({
        "id": user.id,
        "username": user.name,
        "globalName": user.global_name,
        "discriminator": user.discriminator,
        "avatar": get_avatar_url(user.avatar, user.id),
    })
}

fn unknown_user_value(id: Id<UserMarker>) -> JsonValue {
    json!({
        "id": id,
        "username": "Unknown",
        "globalName": JsonValue::Null,
        "discriminator": 0,
        "avatar": DEFAULT_AVATAR,
    })
}

async fn fetch_user_value(discord_http: &Client, user_id: Id<UserMarker>) -> JsonValue {
    match discord_http.user(user_id).await {
        Ok(response) => match response.model().await {
            Ok(user) => user_to_value(&user),
            Err(_) => unknown_user_value(user_id),
        },
        Err(_) => unknown_user_value(user_id),
    }
}

async fn fetch_guild_value(db: &Database, id: Id<GuildMarker>) -> JsonValue {
    match db.get_guild(id).await {
        Ok(Some(guild)) => json!({
            "id": id,
            "name": guild.name,
            "icon": guild.icon.map(|hash| get_guild_icon_url(Some(hash), id)),
        }),
        Ok(None) | Err(_) => json!({
            "id": id,
            "name": JsonValue::Null,
            "icon": JsonValue::Null,
        }),
    }
}

fn register_user(
    ctx: &mut TemplateContext<'_>,
    fn_name: &'static str,
    id_key: &'static str,
    user_id: Id<UserMarker>,
    known: Option<&User>,
    discord_http: Option<&Arc<Client>>,
) {
    ctx.insert(id_key, user_id);

    let cache = Arc::new(match known {
        Some(user) => OnceCell::new_with(Some(TemplateValue::from(user_to_value(user)))),
        None => OnceCell::new(),
    });
    let discord_http = discord_http.cloned();

    ctx.register_async_function(fn_name, move |_| {
        let cache = Arc::clone(&cache);
        let discord_http = discord_http.clone();
        async move {
            let value = cache
                .get_or_init(|| async {
                    let data = match &discord_http {
                        Some(http) => fetch_user_value(http, user_id).await,
                        None => unknown_user_value(user_id),
                    };
                    TemplateValue::from(data)
                })
                .await;
            Ok(value.clone())
        }
    });
}

fn find_interaction_user<'a>(
    interaction: &'a Interaction,
    user_id: Id<UserMarker>,
) -> Option<&'a User> {
    interaction
        .author()
        .filter(|user| user.id == user_id)
        .or_else(|| {
            interaction
                .resolved()
                .and_then(|resolved| resolved.users.get(&user_id))
        })
}

pub trait MessageContextExt {
    fn with_guild(self, db: &Database, guild_id: Id<GuildMarker>) -> Self;
    fn with_user(self, user: &User) -> Self;
    fn with_interaction(
        self,
        interaction: &Interaction,
        db: &Database,
        guild_id: Id<GuildMarker>,
    ) -> Self;
    fn with_moderator(
        self,
        moderator_id: Id<UserMarker>,
        known: Option<&User>,
        discord_http: &Arc<Client>,
    ) -> Self;
    fn with_member(
        self,
        member_id: Id<UserMarker>,
        known: Option<&User>,
        discord_http: &Arc<Client>,
    ) -> Self;
    fn with_case(self, case: &Case, db: &Database, discord_http: &Arc<Client>) -> Self;
    fn with_interaction_case(
        self,
        interaction: &Interaction,
        case: &Case,
        db: &Database,
        discord_http: &Arc<Client>,
    ) -> Self;
}

impl MessageContextExt for TemplateContext<'_> {
    fn with_guild(mut self, db: &Database, guild_id: Id<GuildMarker>) -> Self {
        self.insert("guildId", guild_id);

        let db = db.clone();
        let cache = Arc::new(OnceCell::new());
        self.register_async_function("guild", move |_| {
            let db = db.clone();
            let cache = Arc::clone(&cache);
            async move {
                let value = cache
                    .get_or_init(|| async {
                        TemplateValue::from(fetch_guild_value(&db, guild_id).await)
                    })
                    .await;
                Ok(value.clone())
            }
        });
        self
    }

    fn with_user(mut self, user: &User) -> Self {
        register_user(&mut self, "user", "userId", user.id, Some(user), None);
        self
    }

    fn with_interaction(
        mut self,
        interaction: &Interaction,
        db: &Database,
        guild_id: Id<GuildMarker>,
    ) -> Self {
        self = self.with_guild(db, guild_id);
        match interaction.author() {
            Some(user) => self.with_user(user),
            None => {
                self.insert_value("userId", TemplateValue::Null);
                self.register_async_function("user", |_| async { Ok(TemplateValue::Null) });
                self
            }
        }
    }

    fn with_moderator(
        mut self,
        moderator_id: Id<UserMarker>,
        known: Option<&User>,
        discord_http: &Arc<Client>,
    ) -> Self {
        register_user(
            &mut self,
            "moderator",
            "moderatorId",
            moderator_id,
            known,
            Some(discord_http),
        );
        self
    }

    fn with_member(
        mut self,
        member_id: Id<UserMarker>,
        known: Option<&User>,
        discord_http: &Arc<Client>,
    ) -> Self {
        register_user(
            &mut self,
            "member",
            "memberId",
            member_id,
            known,
            Some(discord_http),
        );
        self
    }

    fn with_case(mut self, case: &Case, db: &Database, discord_http: &Arc<Client>) -> Self {
        self.insert("case", case.to_template_data());
        self.with_guild(db, case.guild_id)
            .with_moderator(case.moderator_id, None, discord_http)
            .with_member(case.member_id, None, discord_http)
    }

    fn with_interaction_case(
        mut self,
        interaction: &Interaction,
        case: &Case,
        db: &Database,
        discord_http: &Arc<Client>,
    ) -> Self {
        self.insert("case", case.to_template_data());
        self.with_interaction(interaction, db, case.guild_id)
            .with_moderator(
                case.moderator_id,
                find_interaction_user(interaction, case.moderator_id),
                discord_http,
            )
            .with_member(
                case.member_id,
                find_interaction_user(interaction, case.member_id),
                discord_http,
            )
    }
}
