use std::{future::Future, pin::Pin};

use message_template::Context as TemplateContext;
use twilight_model::{
    channel::message::{
        Component as DiscordComponent, EmojiReactionType,
        component::{
            ActionRow, Button, ButtonStyle, Container, FileDisplay, MediaGallery, MediaGalleryItem,
            Section, Separator, TextDisplay, Thumbnail, UnfurledMediaItem,
        },
    },
    id::Id,
};

use super::{
    ComponentBindings, RenderError, RenderErrorKind,
    template::{render_bool, render_option, render_text},
};
use crate::message_packs::message::{
    ButtonEmoji, ButtonStyleTemplate, ButtonTemplate, MessageComponent,
};

impl MessageComponent {
    pub(super) fn render<'a>(
        &'a self,
        data: &'a TemplateContext<'a>,
        bindings: &'a ComponentBindings,
    ) -> Pin<Box<dyn Future<Output = Result<Option<DiscordComponent>, RenderError>> + Send + 'a>>
    {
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
                    Ok(render_text(content, data).await?.map(|rendered| {
                        DiscordComponent::TextDisplay(TextDisplay {
                            content: rendered,
                            id: None,
                        })
                    }))
                }
                MessageComponent::Thumbnail {
                    url,
                    description,
                    spoiler,
                } => {
                    let Some(url) = render_text(url, data).await? else {
                        return Ok(None);
                    };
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
                        let Some(url) = render_text(&item.url, data).await? else {
                            continue;
                        };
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
                    let Some(url) = render_text(url, data).await? else {
                        return Ok(None);
                    };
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
            Some(emoji) => emoji.render(data).await?,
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
    async fn render(
        &self,
        data: &TemplateContext<'_>,
    ) -> Result<Option<EmojiReactionType>, RenderError> {
        match self {
            ButtonEmoji::Unicode(name) => Ok(render_text(name, data)
                .await?
                .map(|name| EmojiReactionType::Unicode { name })),
            ButtonEmoji::Custom { id, name, animated } => {
                let Some(rendered_id) = render_text(id, data).await? else {
                    return Ok(None);
                };
                let parsed_id = rendered_id
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| RenderError(RenderErrorKind::InvalidEmojiId(rendered_id)))?;
                Ok(Some(EmojiReactionType::Custom {
                    animated: *animated,
                    id: Id::new(parsed_id),
                    name: render_option(name, data).await?,
                }))
            }
        }
    }
}
