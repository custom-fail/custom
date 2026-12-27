use crate::utils::constants::MAX_REASON_LENGTH;
use twilight_model::channel::message::Component;
use twilight_model::channel::message::component::{Label, TextInput, TextInputStyle};
use twilight_model::http::interaction::InteractionResponseData;

pub enum RepetitiveTextInput {
    Duration(bool),
    Reason(bool),
    Member,
}

pub struct ModalBuilder {
    custom_id: String,
    title: String,
    components: Vec<Component>,
}

impl ModalBuilder {
    pub fn new(custom_id: String, title: String) -> Self {
        Self {
            custom_id,
            title,
            components: vec![],
        }
    }

    pub fn add_custom_component(
        &self,
        label_text: impl Into<String>,
        text_input: TextInput,
    ) -> Self {
        let label = Label {
            component: Box::new(Component::TextInput(text_input)),
            description: None,
            id: None,
            label: label_text.into(),
        };

        Self {
            custom_id: self.custom_id.clone(),
            title: self.title.clone(),
            components: vec![self.components.clone(), vec![Component::Label(label)]].concat(),
        }
    }

    pub fn add_repetitive_component(&self, input_type: RepetitiveTextInput) -> Self {
        match input_type {
            RepetitiveTextInput::Reason(required) => self.add_custom_component(
                "Reason",
                TextInput {
                    id: None,
                    custom_id: "reason".to_string(),
                    #[allow(deprecated)]
                    label: None,
                    max_length: Some(MAX_REASON_LENGTH as u16),
                    min_length: None,
                    placeholder: None,
                    required: Some(required),
                    style: TextInputStyle::Paragraph,
                    value: None,
                },
            ),
            RepetitiveTextInput::Duration(required) => self.add_custom_component(
                "Duration",
                TextInput {
                    id: None,
                    custom_id: "duration".to_string(),
                    #[allow(deprecated)]
                    label: None,
                    max_length: Some(21),
                    min_length: None,
                    placeholder: None,
                    required: Some(required),
                    style: TextInputStyle::Short,
                    value: None,
                },
            ),
            RepetitiveTextInput::Member => self.add_custom_component(
                "Member ID",
                TextInput {
                    id: None,
                    custom_id: "member".to_string(),
                    #[allow(deprecated)]
                    label: None,
                    max_length: Some(21),
                    min_length: None,
                    placeholder: None,
                    required: Some(true),
                    style: TextInputStyle::Short,
                    value: None,
                },
            ),
        }
    }

    pub fn to_interaction_response_data(self) -> InteractionResponseData {
        InteractionResponseData {
            allowed_mentions: None,
            attachments: None,
            choices: None,
            components: Some(self.components),
            content: None,
            custom_id: Some(self.custom_id),
            embeds: None,
            flags: None,
            title: Some(self.title),
            tts: None,
            poll: None,
        }
    }
}
