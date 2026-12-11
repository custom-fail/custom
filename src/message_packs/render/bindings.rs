use std::collections::HashMap;

use twilight_model::channel::message::Component as DiscordComponent;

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
    pub(super) buttons: HashMap<String, ButtonBinding>,
    pub(super) slots: HashMap<String, DiscordComponent>,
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
