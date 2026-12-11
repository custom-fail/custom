mod bindings;
mod components;
mod embed;
mod error;
mod template;

pub use bindings::ComponentBindings;
pub use error::{RenderError, RenderErrorKind};

use message_template::Context as TemplateContext;
use tokio::runtime::Handle;
use twilight_model::{
    channel::message::{
        AllowedMentions, Component as DiscordComponent, MessageFlags, component::TextDisplay,
    },
    http::interaction::InteractionResponseData,
};

use super::{
    GuildMessagePacks, MessageKey, MessagePacksManager,
    message::{Message, MessageComponent},
};
use template::render_option;

/// Appends a rendered secondary message (such as `case.moderation-log`) onto a primary response,
/// preserving Discord Components V2 rules (`IS_COMPONENTS_V2` cannot be combined with `content`/`embeds`).
pub fn append_rendered_message(
    target: &mut InteractionResponseData,
    extra: InteractionResponseData,
) {
    let target_is_v2 = target
        .flags
        .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2));
    let extra_is_v2 = extra
        .flags
        .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2));

    if target_is_v2 || extra_is_v2 {
        let mut flags = target.flags.unwrap_or_else(MessageFlags::empty);
        flags.insert(MessageFlags::IS_COMPONENTS_V2);
        target.flags = Some(flags);

        let components = target.components.get_or_insert_with(Vec::new);
        if let Some(content) = target.content.take()
            && !content.is_empty()
        {
            components.insert(
                0,
                DiscordComponent::TextDisplay(TextDisplay { content, id: None }),
            );
        }
        target.embeds = None;

        if let Some(extra_content) = extra.content
            && !extra_content.is_empty()
        {
            components.push(DiscordComponent::TextDisplay(TextDisplay {
                content: extra_content,
                id: None,
            }));
        }
        if let Some(extra_components) = extra.components {
            components.extend(extra_components);
        }
    } else {
        if let Some(extra_embeds) = extra.embeds {
            target
                .embeds
                .get_or_insert_with(Vec::new)
                .extend(extra_embeds);
        }
        if let Some(extra_components) = extra.components {
            target
                .components
                .get_or_insert_with(Vec::new)
                .extend(extra_components);
        }
    }
}

impl MessagePacksManager {
    fn get_message<'a>(
        &'a self,
        guild_packs: &GuildMessagePacks,
        key: MessageKey,
    ) -> Option<&'a Message> {
        guild_packs
            .0
            .iter()
            .filter(|entry| entry.contains(key))
            .find_map(|entry| self.custom.get(&entry.name)?.get(&key))
            .or_else(|| self.default.get(&key))
    }

    pub fn has_message(&self, guild_packs: &GuildMessagePacks, key: MessageKey) -> bool {
        self.get_message(guild_packs, key).is_some()
    }

    pub async fn render_message<F>(
        &'static self,
        guild_packs: &GuildMessagePacks,
        key: MessageKey,
        build_context: F,
    ) -> Result<InteractionResponseData, RenderError>
    where
        F: FnOnce() -> TemplateContext<'static> + Send + 'static,
    {
        self.render_message_with_bindings(
            guild_packs,
            key,
            ComponentBindings::default(),
            build_context,
        )
        .await
    }

    pub async fn render_message_with_bindings<F>(
        &'static self,
        guild_packs: &GuildMessagePacks,
        key: MessageKey,
        bindings: ComponentBindings,
        build_context: F,
    ) -> Result<InteractionResponseData, RenderError>
    where
        F: FnOnce() -> TemplateContext<'static> + Send + 'static,
    {
        let message = self
            .get_message(guild_packs, key)
            .ok_or(RenderError(RenderErrorKind::InvalidMessage(key)))?;

        let handle = Handle::current();
        tokio::task::spawn_blocking(move || {
            handle.block_on(async move {
                let template_ctx = build_context();
                message.render(&template_ctx, &bindings).await
            })
        })
        .await
        .map_err(|err| RenderError(RenderErrorKind::TaskJoin(err)))?
    }
}

impl GuildMessagePacks {
    pub fn has_message(&self, key: MessageKey) -> bool {
        MessagePacksManager::global().has_message(self, key)
    }

    pub async fn render_message<F>(
        &self,
        key: MessageKey,
        build_context: F,
    ) -> Result<InteractionResponseData, RenderError>
    where
        F: FnOnce() -> TemplateContext<'static> + Send + 'static,
    {
        MessagePacksManager::global()
            .render_message(self, key, build_context)
            .await
    }

    pub async fn render_message_with_bindings<F>(
        &self,
        key: MessageKey,
        bindings: ComponentBindings,
        build_context: F,
    ) -> Result<InteractionResponseData, RenderError>
    where
        F: FnOnce() -> TemplateContext<'static> + Send + 'static,
    {
        MessagePacksManager::global()
            .render_message_with_bindings(self, key, bindings, build_context)
            .await
    }
}

impl Message {
    async fn render(
        &self,
        data: &TemplateContext<'_>,
        bindings: &ComponentBindings,
    ) -> Result<InteractionResponseData, RenderError> {
        let mut components = Vec::with_capacity(self.components.len());
        for component in &self.components {
            if let Some(rendered) = component.render(data, bindings).await? {
                components.push(rendered);
            }
        }

        let is_v2 = self
            .components_v2
            .unwrap_or_else(|| self.components.iter().any(MessageComponent::is_v2));

        let mut flags = MessageFlags::empty();
        if self.ephemeral {
            flags.insert(MessageFlags::EPHEMERAL);
        }
        if is_v2 {
            flags.insert(MessageFlags::IS_COMPONENTS_V2);
        }

        let (content, embeds) = if is_v2 {
            (None, None)
        } else {
            let mut embeds = Vec::with_capacity(self.embeds.len());
            for embed in &self.embeds {
                embeds.push(embed.render(data).await?);
            }
            (
                render_option(&self.content, data).await?,
                if embeds.is_empty() {
                    None
                } else {
                    Some(embeds)
                },
            )
        };

        Ok(InteractionResponseData {
            allowed_mentions: Some(AllowedMentions {
                parse: vec![],
                replied_user: true,
                roles: vec![],
                users: vec![],
            }),
            attachments: None,
            choices: None,
            components: if components.is_empty() {
                None
            } else {
                Some(components)
            },
            content,
            custom_id: None,
            embeds,
            flags: if flags.is_empty() { None } else { Some(flags) },
            title: None,
            tts: Some(false),
            poll: None,
        })
    }
}
