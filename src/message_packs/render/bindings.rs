use std::collections::HashMap;

use twilight_model::channel::message::Component as DiscordComponent;

/// Code-controlled bindings for interactive actions and dynamic component slots.
#[derive(Default, Clone, Debug)]
pub struct ComponentBindings {
    pub(super) actions: HashMap<String, String>,
    pub(super) slots: HashMap<String, DiscordComponent>,
}

impl ComponentBindings {
    /// Binds logical `action` keys to protected Discord `custom_id`s.
    #[allow(dead_code)]
    pub fn actions<I, K, V>(mut self, actions: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        for (action, custom_id) in actions {
            self.actions.insert(action.into(), custom_id.into());
        }
        self
    }

    /// Binds a named component slot (e.g. a dynamic `SelectMenu` ActionRow).
    pub fn slot(mut self, name: impl Into<String>, component: DiscordComponent) -> Self {
        self.slots.insert(name.into(), component);
        self
    }
}
