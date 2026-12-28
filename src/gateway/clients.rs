use crate::all_macro;
use crate::database::Database;
use crate::utils::errors::Error;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;
all_macro!(
    cfg(feature = "custom-clients");
    use crate::context::Context;
    use crate::gateway::shard::connect_shards;
    use tokio::task::JoinHandle;
);

pub type DiscordClients = Arc<DashMap<Id<ApplicationMarker>, Arc<Client>>>;

pub trait LoadDiscordClients {
    async fn load(db: &Database) -> Result<DiscordClients, Error>;

    #[cfg(feature = "custom-clients")]
    fn start(&self, context: Arc<Context>) -> Vec<JoinHandle<()>>;
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ClientData {
    pub application_id: Id<ApplicationMarker>,
    pub token: String,
}

impl LoadDiscordClients for DiscordClients {
    async fn load(db: &Database) -> Result<Self, Error> {
        let clients_data = db.get_clients().await?;

        let clients = clients_data
            .iter()
            .map(|client| {
                let client = client.to_owned();
                (client.application_id, Arc::new(Client::new(client.token)))
            })
            .collect::<Vec<(Id<ApplicationMarker>, Arc<Client>)>>();

        Ok(Arc::new(DashMap::from_iter(clients)))
    }

    #[cfg(feature = "custom-clients")]
    fn start(&self, context: Arc<Context>) -> Vec<JoinHandle<()>> {
        let mut clients = vec![];
        for value in self.iter() {
            clients.push(tokio::spawn(connect_shards(
                (value.key().to_string(), value.to_owned()),
                context.to_owned(),
            )));
        }
        clients
    }
}
