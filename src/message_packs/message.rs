use serde::{Deserialize, Serialize};
use twilight_model::channel::message::{
    component::{ButtonStyle, SeparatorSpacingSize},
    embed::{EmbedAuthor, EmbedFooter},
};

use super::MessageKey;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum MessageInclude {
    Single(MessageKey),
    Multiple(Vec<MessageKey>),
}

impl MessageInclude {
    pub fn keys(&self) -> &[MessageKey] {
        match self {
            Self::Single(key) => std::slice::from_ref(key),
            Self::Multiple(keys) => keys.as_slice(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Message {
    #[serde(default)]
    pub include: Option<MessageInclude>,
    pub content: Option<String>,
    #[serde(default)]
    pub ephemeral: bool,
    #[serde(default)]
    pub embeds: Vec<Embed>,
    #[serde(default)]
    pub components: Vec<MessageComponent>,
    #[serde(default)]
    pub components_v2: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Embed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub footer: Option<TextIcon>,
    #[serde(default)]
    pub fields: Vec<EmbedField>,
    pub author: Option<TextIcon>,
    pub color: Option<u32>,
    pub image: Option<String>,
    pub video: Option<String>,
    pub url: Option<String>,
    pub timestamp: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EmbedField {
    pub inline: Option<String>,
    pub name: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TextIcon {
    pub text: String,
    pub icon_url: Option<String>,
}

impl From<TextIcon> for EmbedAuthor {
    fn from(icon: TextIcon) -> Self {
        EmbedAuthor {
            icon_url: icon.icon_url.clone(),
            name: icon.text,
            proxy_icon_url: icon.icon_url,
            url: None,
        }
    }
}

impl From<TextIcon> for EmbedFooter {
    fn from(icon: TextIcon) -> Self {
        EmbedFooter {
            icon_url: icon.icon_url.clone(),
            proxy_icon_url: icon.icon_url,
            text: icon.text,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SeparatorSpacing {
    #[default]
    Small,
    Large,
}

impl From<SeparatorSpacing> for SeparatorSpacingSize {
    fn from(value: SeparatorSpacing) -> Self {
        match value {
            SeparatorSpacing::Small => SeparatorSpacingSize::Small,
            SeparatorSpacing::Large => SeparatorSpacingSize::Large,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonStyleTemplate {
    #[default]
    Primary,
    Secondary,
    Success,
    Danger,
    Link,
}

impl From<ButtonStyleTemplate> for ButtonStyle {
    fn from(value: ButtonStyleTemplate) -> Self {
        match value {
            ButtonStyleTemplate::Primary => ButtonStyle::Primary,
            ButtonStyleTemplate::Secondary => ButtonStyle::Secondary,
            ButtonStyleTemplate::Success => ButtonStyle::Success,
            ButtonStyleTemplate::Danger => ButtonStyle::Danger,
            ButtonStyleTemplate::Link => ButtonStyle::Link,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum ButtonEmoji {
    Unicode(String),
    Custom {
        id: String,
        name: Option<String>,
        #[serde(default)]
        animated: bool,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ButtonTemplate {
    /// Logical action key bound by code (e.g. `"warn"`, `"next-page"`).
    /// When set, the button's `custom_id` is always supplied by code and cannot be overridden.
    pub action: Option<String>,
    /// Static `custom_id` used only when neither `action` nor `url` is provided.
    pub custom_id: Option<String>,
    pub label: Option<String>,
    pub emoji: Option<ButtonEmoji>,
    #[serde(default)]
    pub style: ButtonStyleTemplate,
    pub url: Option<String>,
    pub disabled: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MediaGalleryItemTemplate {
    pub url: String,
    pub description: Option<String>,
    #[serde(default)]
    pub spoiler: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum MessageComponent {
    ActionRow {
        #[serde(default)]
        components: Vec<MessageComponent>,
    },
    Button(ButtonTemplate),
    Container {
        accent_color: Option<u32>,
        #[serde(default)]
        spoiler: bool,
        #[serde(default)]
        components: Vec<MessageComponent>,
    },
    Section {
        #[serde(default)]
        components: Vec<MessageComponent>,
        accessory: Box<MessageComponent>,
    },
    TextDisplay {
        content: String,
    },
    Thumbnail {
        url: String,
        description: Option<String>,
        #[serde(default)]
        spoiler: bool,
    },
    MediaGallery {
        #[serde(default)]
        items: Vec<MediaGalleryItemTemplate>,
    },
    File {
        url: String,
        #[serde(default)]
        spoiler: bool,
    },
    Separator {
        #[serde(default = "default_true")]
        divider: bool,
        #[serde(default)]
        spacing: SeparatorSpacing,
    },
    /// Named placeholder where code injects a pre-built Discord component (e.g. a dynamic SelectMenu).
    Slot {
        name: String,
    },
}

impl MessageComponent {
    pub fn is_v2(&self) -> bool {
        match self {
            MessageComponent::Container { .. }
            | MessageComponent::Section { .. }
            | MessageComponent::TextDisplay { .. }
            | MessageComponent::Thumbnail { .. }
            | MessageComponent::MediaGallery { .. }
            | MessageComponent::File { .. }
            | MessageComponent::Separator { .. } => true,
            MessageComponent::ActionRow { components } => components.iter().any(Self::is_v2),
            MessageComponent::Button(_) | MessageComponent::Slot { .. } => false,
        }
    }
}
