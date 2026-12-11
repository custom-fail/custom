use std::{
    collections::HashMap,
    fmt,
    future::Future,
    pin::Pin,
    str::{FromStr, ParseBoolError},
};

use message_template::{Context as TemplateContext, ExecutionResult, Value};
use tokio::runtime::Handle;
use twilight_model::{
    channel::message::{
        AllowedMentions, Component as DiscordComponent, EmojiReactionType, MessageFlags,
        component::{
            ActionRow, Button, ButtonStyle, Container, FileDisplay, MediaGallery, MediaGalleryItem,
            Section, Separator, TextDisplay, Thumbnail, UnfurledMediaItem,
        },
        embed::{
            Embed as DiscordEmbed, EmbedField as DiscordEmbedField, EmbedImage, EmbedThumbnail,
            EmbedVideo,
        },
    },
    http::interaction::InteractionResponseData,
    id::Id,
    util::Timestamp,
};

use super::{
    GuildMessagePacks, MessageKey, MessagePacksManager,
    message::{
        ButtonEmoji, ButtonStyleTemplate, ButtonTemplate, Embed, EmbedField, Message,
        MessageComponent, TextIcon,
    },
};

#[derive(Debug)]
pub enum RenderErrorKind {
    Template(String),
    InvalidMessage(MessageKey),
    BoolConversion(ParseBoolError),
    MissingButtonBinding(String),
    InvalidButtonConfiguration(String),
    InvalidEmojiId(String),
    TaskJoin(tokio::task::JoinError),
}

#[derive(Debug)]
pub struct RenderError(pub RenderErrorKind);

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            RenderErrorKind::Template(err) => write!(f, "{err}"),
            RenderErrorKind::InvalidMessage(name) => {
                write!(f, "Cannot find matching message for {name}")
            }
            RenderErrorKind::BoolConversion(output) => {
                write!(f, "{output} while converting to boolean")
            }
            RenderErrorKind::MissingButtonBinding(action) => {
                write!(f, "Missing bound custom_id for button action '{action}'")
            }
            RenderErrorKind::InvalidButtonConfiguration(msg) => write!(f, "{msg}"),
            RenderErrorKind::InvalidEmojiId(id) => write!(f, "Invalid custom emoji id '{id}'"),
            RenderErrorKind::TaskJoin(err) => write!(f, "Failed to render template: {err}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Immutable button binding provided by application code.
/// Templates can customize label, style, emoji, and placement, while `custom_id`
/// (and an optional forced `disabled` state) remain controlled by code.
#[derive(Clone, Debug)]
pub struct ButtonBinding {
    pub custom_id: String,
    pub disabled: Option<bool>,
}

/// Code-controlled bindings for interactive buttons and dynamic component slots.
#[derive(Default, Clone, Debug)]
pub struct ComponentBindings {
    buttons: HashMap<String, ButtonBinding>,
    slots: HashMap<String, DiscordComponent>,
}

impl ComponentBindings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds a logical button `action` key to a protected Discord `custom_id`.
    #[allow(dead_code)]
    pub fn button(mut self, action: impl Into<String>, custom_id: impl Into<String>) -> Self {
        self.buttons.insert(
            action.into(),
            ButtonBinding {
                custom_id: custom_id.into(),
                disabled: None,
            },
        );
        self
    }

    /// Binds a logical button `action` key to a protected `custom_id` and forces its `disabled` state.
    #[allow(dead_code)]
    pub fn button_with_disabled(
        mut self,
        action: impl Into<String>,
        custom_id: impl Into<String>,
        disabled: bool,
    ) -> Self {
        self.buttons.insert(
            action.into(),
            ButtonBinding {
                custom_id: custom_id.into(),
                disabled: Some(disabled),
            },
        );
        self
    }

    /// Binds a named component slot (e.g. a dynamic `SelectMenu` ActionRow).
    pub fn slot(mut self, name: impl Into<String>, component: DiscordComponent) -> Self {
        self.slots.insert(name.into(), component);
        self
    }
}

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

async fn render_option(
    target: &Option<String>,
    data: &TemplateContext<'_>,
) -> Result<Option<String>, RenderError> {
    let Some(template) = target.as_ref() else {
        return Ok(None);
    };

    let content = render_string(template, data).await?;
    if content == "!Skip" {
        Ok(None)
    } else {
        Ok(Some(content))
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

impl MessageComponent {
    fn render<'a>(
        &'a self,
        data: &'a TemplateContext<'a>,
        bindings: &'a ComponentBindings,
    ) -> Pin<Box<dyn Future<Output = Result<Option<DiscordComponent>, RenderError>> + 'a>> {
        Box::pin(async move {
            match self {
                MessageComponent::ActionRow { components } => {
                    let mut rendered = Vec::with_capacity(components.len());
                    for child in components {
                        if let Some(item) = child.render(data, bindings).await? {
                            rendered.push(item);
                        }
                    }
                    if rendered.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(DiscordComponent::ActionRow(ActionRow {
                            id: None,
                            components: rendered,
                        })))
                    }
                }
                MessageComponent::Button(button) => Ok(button
                    .render(data, bindings)
                    .await?
                    .map(DiscordComponent::Button)),
                MessageComponent::Container {
                    accent_color,
                    spoiler,
                    components,
                } => {
                    let mut rendered = Vec::with_capacity(components.len());
                    for child in components {
                        if let Some(item) = child.render(data, bindings).await? {
                            rendered.push(item);
                        }
                    }
                    if rendered.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(DiscordComponent::Container(Container {
                            accent_color: accent_color.map(Some),
                            components: rendered,
                            id: None,
                            spoiler: if *spoiler { Some(true) } else { None },
                        })))
                    }
                }
                MessageComponent::Section {
                    components,
                    accessory,
                } => {
                    let mut rendered = Vec::with_capacity(components.len());
                    for child in components {
                        if let Some(item) = child.render(data, bindings).await? {
                            rendered.push(item);
                        }
                    }
                    if rendered.is_empty() {
                        return Ok(None);
                    }
                    let Some(accessory) = accessory.render(data, bindings).await? else {
                        return Ok(None);
                    };
                    Ok(Some(DiscordComponent::Section(Section {
                        accessory: Box::new(accessory),
                        components: rendered,
                        id: None,
                    })))
                }
                MessageComponent::TextDisplay { content } => {
                    let rendered = render_string(content, data).await?;
                    if rendered == "!Skip" {
                        Ok(None)
                    } else {
                        Ok(Some(DiscordComponent::TextDisplay(TextDisplay {
                            content: rendered,
                            id: None,
                        })))
                    }
                }
                MessageComponent::Thumbnail {
                    url,
                    description,
                    spoiler,
                } => {
                    let url = render_string(url, data).await?;
                    if url == "!Skip" {
                        return Ok(None);
                    }
                    let description = render_option(description, data).await?;
                    Ok(Some(DiscordComponent::Thumbnail(Thumbnail {
                        description: description.map(Some),
                        id: None,
                        media: UnfurledMediaItem {
                            content_type: None,
                            height: None,
                            proxy_url: None,
                            url,
                            width: None,
                        },
                        spoiler: if *spoiler { Some(true) } else { None },
                    })))
                }
                MessageComponent::MediaGallery { items } => {
                    let mut rendered = Vec::with_capacity(items.len());
                    for item in items {
                        let url = render_string(&item.url, data).await?;
                        if url == "!Skip" {
                            continue;
                        }
                        let description = render_option(&item.description, data).await?;
                        rendered.push(MediaGalleryItem {
                            description,
                            media: UnfurledMediaItem {
                                content_type: None,
                                height: None,
                                proxy_url: None,
                                url,
                                width: None,
                            },
                            spoiler: if item.spoiler { Some(true) } else { None },
                        });
                    }
                    if rendered.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(DiscordComponent::MediaGallery(MediaGallery {
                            id: None,
                            items: rendered,
                        })))
                    }
                }
                MessageComponent::File { url, spoiler } => {
                    let url = render_string(url, data).await?;
                    if url == "!Skip" {
                        return Ok(None);
                    }
                    Ok(Some(DiscordComponent::File(FileDisplay {
                        file: UnfurledMediaItem {
                            content_type: None,
                            height: None,
                            proxy_url: None,
                            url,
                            width: None,
                        },
                        id: None,
                        spoiler: if *spoiler { Some(true) } else { None },
                    })))
                }
                MessageComponent::Separator { divider, spacing } => {
                    Ok(Some(DiscordComponent::Separator(Separator {
                        divider: Some(*divider),
                        id: None,
                        spacing: Some((*spacing).into()),
                    })))
                }
                MessageComponent::Slot { name } => Ok(bindings.slots.get(name).cloned()),
            }
        })
    }
}

impl ButtonTemplate {
    async fn render(
        &self,
        data: &TemplateContext<'_>,
        bindings: &ComponentBindings,
    ) -> Result<Option<Button>, RenderError> {
        let label = render_option(&self.label, data).await?;
        let emoji = match &self.emoji {
            Some(emoji) => Some(emoji.render(data).await?),
            None => None,
        };
        let template_disabled = match &self.disabled {
            Some(disabled) => render_bool(disabled, data).await?,
            None => false,
        };

        if let Some(action) = &self.action {
            let binding = bindings.buttons.get(action).ok_or_else(|| {
                RenderError(RenderErrorKind::MissingButtonBinding(action.clone()))
            })?;

            if self.style == ButtonStyleTemplate::Link || self.url.is_some() {
                return Err(RenderError(RenderErrorKind::InvalidButtonConfiguration(
                    format!("Bound button action '{action}' cannot use link style or url"),
                )));
            }

            return Ok(Some(Button {
                custom_id: Some(binding.custom_id.clone()),
                disabled: binding.disabled.unwrap_or(template_disabled),
                emoji,
                id: None,
                label,
                sku_id: None,
                style: self.style.into(),
                url: None,
            }));
        }

        if let Some(url) = render_option(&self.url, data).await? {
            return Ok(Some(Button {
                custom_id: None,
                disabled: template_disabled,
                emoji,
                id: None,
                label,
                sku_id: None,
                style: ButtonStyle::Link,
                url: Some(url),
            }));
        }

        let custom_id = render_option(&self.custom_id, data).await?;
        if custom_id.is_none() {
            return Err(RenderError(RenderErrorKind::InvalidButtonConfiguration(
                "Button must specify `action`, `url`, or `custom_id`".to_string(),
            )));
        }

        Ok(Some(Button {
            custom_id,
            disabled: template_disabled,
            emoji,
            id: None,
            label,
            sku_id: None,
            style: self.style.into(),
            url: None,
        }))
    }
}

impl ButtonEmoji {
    async fn render(&self, data: &TemplateContext<'_>) -> Result<EmojiReactionType, RenderError> {
        match self {
            ButtonEmoji::Unicode(name) => Ok(EmojiReactionType::Unicode {
                name: render_string(name, data).await?,
            }),
            ButtonEmoji::Custom { id, name, animated } => {
                let rendered_id = render_string(id, data).await?;
                let parsed_id = rendered_id
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| RenderError(RenderErrorKind::InvalidEmojiId(rendered_id)))?;
                Ok(EmojiReactionType::Custom {
                    animated: *animated,
                    id: Id::new(parsed_id),
                    name: render_option(name, data).await?,
                })
            }
        }
    }
}

impl Embed {
    async fn render(&self, data: &TemplateContext<'_>) -> Result<DiscordEmbed, RenderError> {
        let mut fields = Vec::with_capacity(self.fields.len());
        for field in &self.fields {
            let rendered = field.render(data).await?;
            if rendered.name == "!SkipAll" || rendered.value == "!SkipAll" {
                continue;
            }
            fields.push(rendered);
        }

        let author = match &self.author {
            Some(author) => Some(author.render(data).await?.into()),
            None => None,
        };

        let footer = match &self.footer {
            Some(footer) => Some(footer.render(data).await?.into()),
            None => None,
        };

        Ok(DiscordEmbed {
            author,
            color: self.color,
            description: render_option(&self.description, data).await?,
            fields,
            flags: None,
            footer,
            image: render_option(&self.image, data)
                .await?
                .map(|image| EmbedImage {
                    height: None,
                    proxy_url: Some(image.clone()),
                    url: image,
                    width: None,
                    content_type: None,
                    placeholder: None,
                    placeholder_version: None,
                    flags: None,
                }),
            kind: String::new(),
            provider: None,
            thumbnail: render_option(&self.thumbnail, data)
                .await?
                .map(|thumbnail| EmbedThumbnail {
                    height: None,
                    proxy_url: Some(thumbnail.clone()),
                    url: thumbnail,
                    width: None,
                }),
            timestamp: render_option(&self.timestamp, data).await?.and_then(|ts| {
                let trimmed = ts.trim();
                if let Ok(secs) = trimmed.parse::<i64>() {
                    Timestamp::from_secs(secs).ok()
                } else {
                    Timestamp::parse(trimmed).ok()
                }
            }),
            title: render_option(&self.title, data).await?,
            url: render_option(&self.url, data).await?,
            video: render_option(&self.video, data)
                .await?
                .map(|video| EmbedVideo {
                    height: None,
                    proxy_url: Some(video.clone()),
                    url: Some(video),
                    width: None,
                    content_type: None,
                    placeholder: None,
                    placeholder_version: None,
                    flags: None,
                }),
        })
    }
}

impl TextIcon {
    async fn render(&self, data: &TemplateContext<'_>) -> Result<TextIcon, RenderError> {
        Ok(TextIcon {
            text: render_string(&self.text, data).await?,
            icon_url: render_option(&self.icon_url, data).await?,
        })
    }
}

impl EmbedField {
    async fn render(&self, data: &TemplateContext<'_>) -> Result<DiscordEmbedField, RenderError> {
        let inline = match &self.inline {
            Some(inline_template) => render_bool(inline_template, data).await?,
            None => false,
        };

        Ok(DiscordEmbedField {
            inline,
            name: render_string(&self.name, data).await?,
            value: render_string(&self.value, data).await?,
        })
    }
}

async fn render_string(
    content: &str,
    context: &TemplateContext<'_>,
) -> Result<String, RenderError> {
    if !content.contains("{{") {
        return Ok(content.to_string());
    }

    match message_template::run(content, Some(context))
        .await
        .map_err(|err| RenderError(RenderErrorKind::Template(err)))?
    {
        ExecutionResult::Template(output) => Ok(output),
        ExecutionResult::Value(Value::Null) => Ok("!Skip".to_string()),
        ExecutionResult::Value(value) => Ok(value.to_string()),
    }
}

async fn render_bool(content: &str, context: &TemplateContext<'_>) -> Result<bool, RenderError> {
    match message_template::run(content, Some(context))
        .await
        .map_err(|err| RenderError(RenderErrorKind::Template(err)))?
    {
        ExecutionResult::Value(Value::Bool(value)) => Ok(value),
        ExecutionResult::Value(Value::Null) => Ok(false),
        ExecutionResult::Value(value) => {
            let text = value.to_string();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(false)
            } else {
                bool::from_str(trimmed)
                    .map_err(|err| RenderError(RenderErrorKind::BoolConversion(err)))
            }
        }
        ExecutionResult::Template(output) => {
            let trimmed = output.trim();
            if trimmed.is_empty() {
                Ok(false)
            } else {
                bool::from_str(trimmed)
                    .map_err(|err| RenderError(RenderErrorKind::BoolConversion(err)))
            }
        }
    }
}
