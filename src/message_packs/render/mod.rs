mod bindings;
mod components;
mod embed;
mod error;
mod template;

pub use error::{RenderError, RenderErrorKind};

use std::{
    future::{Future, IntoFuture},
    pin::Pin,
};

use bindings::ComponentBindings;
use message_template::Context as TemplateContext;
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

/// Combines a secondary rendered message (such as an `include`d template) onto a primary response,
/// preserving Discord Components V2 rules (`IS_COMPONENTS_V2` cannot be combined with `content`/`embeds`).
fn merge_rendered_message(target: &mut InteractionResponseData, extra: InteractionResponseData) {
    let target_is_v2 = target
        .flags
        .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2));
    let extra_is_v2 = extra
        .flags
        .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2));

    if let Some(extra_flags) = extra.flags
        && extra_flags.contains(MessageFlags::EPHEMERAL)
    {
        let mut flags = target.flags.unwrap_or_else(MessageFlags::empty);
        flags.insert(MessageFlags::EPHEMERAL);
        target.flags = Some(flags);
    }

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
        if let Some(extra_content) = extra.content
            && !extra_content.is_empty()
        {
            match &mut target.content {
                Some(content) if !content.is_empty() => {
                    content.push('\n');
                    content.push_str(&extra_content);
                }
                _ => target.content = Some(extra_content),
            }
        }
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

    fn render_key<'a>(
        &'a self,
        guild_packs: &'a GuildMessagePacks,
        key: MessageKey,
        bindings: &'a ComponentBindings,
        data: &'a TemplateContext<'a>,
        visited: u64,
    ) -> Pin<Box<dyn Future<Output = Result<InteractionResponseData, RenderError>> + Send + 'a>>
    {
        Box::pin(async move {
            if (visited & key.bit()) != 0 {
                return Err(RenderError(RenderErrorKind::CyclicInclude(key)));
            }
            let visited = visited | key.bit();

            let message = self
                .get_message(guild_packs, key)
                .ok_or(RenderError(RenderErrorKind::InvalidMessage(key)))?;

            let mut rendered = message.render(data, bindings).await?;

            if let Some(include) = &message.include {
                for &included_key in include.keys() {
                    let extra = self
                        .render_key(guild_packs, included_key, bindings, data, visited)
                        .await?;
                    merge_rendered_message(&mut rendered, extra);
                }
            }

            Ok(rendered)
        })
    }

    pub fn render_message<'a>(
        &'a self,
        guild_packs: &'a GuildMessagePacks,
        key: MessageKey,
        data: &'a TemplateContext<'a>,
    ) -> RenderBuilder<'a> {
        RenderBuilder {
            manager: self,
            guild_packs,
            key,
            data,
            bindings: ComponentBindings::default(),
        }
    }
}

impl GuildMessagePacks {
    pub fn render_message<'a>(
        &'a self,
        key: MessageKey,
        data: &'a TemplateContext<'a>,
    ) -> RenderBuilder<'a> {
        MessagePacksManager::global().render_message(self, key, data)
    }
}

pub struct RenderBuilder<'a> {
    manager: &'a MessagePacksManager,
    guild_packs: &'a GuildMessagePacks,
    key: MessageKey,
    data: &'a TemplateContext<'a>,
    bindings: ComponentBindings,
}

impl RenderBuilder<'_> {
    /// Binds logical `action` keys to protected Discord `custom_id`s.
    /// Any action not bound here falls back to `custom_id: Some("none")`.
    #[allow(dead_code)]
    pub fn actions<I, K, V>(mut self, actions: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.bindings = self.bindings.actions(actions);
        self
    }

    /// Binds a named component slot (e.g. a dynamic `SelectMenu` ActionRow).
    pub fn slot(mut self, name: impl Into<String>, component: DiscordComponent) -> Self {
        self.bindings = self.bindings.slot(name, component);
        self
    }
}

impl<'a> IntoFuture for RenderBuilder<'a> {
    type Output = Result<InteractionResponseData, RenderError>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            self.manager
                .render_key(self.guild_packs, self.key, &self.bindings, self.data, 0)
                .await
        })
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
