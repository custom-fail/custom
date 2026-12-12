use std::collections::HashMap;

use twilight_model::channel::message::Component as DiscordComponent;

#[derive(Default, Clone, Debug)]
pub struct ComponentBindings {
    pub(super) actions: HashMap<String, String>,
    pub(super) slots: HashMap<String, DiscordComponent>,
}

impl ComponentBindings {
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

    pub fn slot(mut self, name: impl Into<String>, component: DiscordComponent) -> Self {
        self.slots.insert(name.into(), component);
        self
    }
}
