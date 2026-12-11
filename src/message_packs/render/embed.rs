use message_template::Context as TemplateContext;
use twilight_model::{
    channel::message::embed::{
        Embed as DiscordEmbed, EmbedField as DiscordEmbedField, EmbedImage, EmbedThumbnail,
        EmbedVideo,
    },
    util::Timestamp,
};

use super::{
    RenderError,
    template::{render_bool, render_option, render_text},
};
use crate::message_packs::message::{Embed, EmbedField, TextIcon};

impl Embed {
    pub(super) async fn render(
        &self,
        data: &TemplateContext<'_>,
    ) -> Result<DiscordEmbed, RenderError> {
        let mut fields = Vec::with_capacity(self.fields.len());
        for field in &self.fields {
            if let Some(rendered) = field.render(data).await? {
                fields.push(rendered);
            }
        }

        let author = match &self.author {
            Some(author) => author.render(data).await?.map(Into::into),
            None => None,
        };

        let footer = match &self.footer {
            Some(footer) => footer.render(data).await?.map(Into::into),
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
    async fn render(&self, data: &TemplateContext<'_>) -> Result<Option<TextIcon>, RenderError> {
        let Some(text) = render_text(&self.text, data).await? else {
            return Ok(None);
        };
        Ok(Some(TextIcon {
            text,
            icon_url: render_option(&self.icon_url, data).await?,
        }))
    }
}

impl EmbedField {
    async fn render(
        &self,
        data: &TemplateContext<'_>,
    ) -> Result<Option<DiscordEmbedField>, RenderError> {
        let Some(name) = render_text(&self.name, data).await? else {
            return Ok(None);
        };
        let Some(value) = render_text(&self.value, data).await? else {
            return Ok(None);
        };
        let inline = match &self.inline {
            Some(inline_template) => render_bool(inline_template, data).await?,
            None => false,
        };

        Ok(Some(DiscordEmbedField {
            inline,
            name,
            value,
        }))
    }
}
