use crate::context::Context;
#[cfg(any(feature = "tasks", feature = "custom-clients", feature = "api"))]
use crate::gateway::clients::{DiscordClients, LoadDiscordClients};
use dotenv::dotenv;
use std::sync::Arc;
use tokio::task::JoinHandle;
use tracing::info;
use twilight_http::Client;

all_macro!(
    cfg(any(feature = "gateway", feature = "custom-clients"));
    mod events;
    mod links;
    mod bucket;
);

mod context;

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "tasks",
    feature = "api"
))]
mod gateway;

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
mod application;
#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
mod commands;
mod database;
mod models;
mod server;
#[cfg(feature = "tasks")]
mod tasks;
mod tracing_init;
pub mod utils;

#[tokio::main]
async fn main() {
    dotenv().ok();

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    tracing_init::init();
    info!("starting app");

    let discord_token = env_unwrap!("DISCORD_TOKEN");
    let main_http = Arc::new(Client::new(discord_token.to_owned()));
    let current_user = main_http
        .current_user()
        .await
        .unwrap()
        .model()
        .await
        .unwrap();
    info!(
        "current user fetched: {}#{}",
        current_user.name, current_user.discriminator
    );
    #[cfg(feature = "api")]
    let application_id = current_user.id.cast();

    let context = Arc::new(
        Context::new(
            #[cfg(feature = "api")]
            application_id,
        )
        .await,
    );
    let cloned_context = context.clone();
    tokio::spawn(async move {
        let context = cloned_context;
        context
            .redis
            .watch_config_updates(&context.mongodb)
            .await
            .unwrap();
    });

    let mut threads: Vec<JoinHandle<()>> = vec![];

    #[cfg(any(feature = "tasks", feature = "custom-clients", feature = "api"))]
    let discord_clients = DiscordClients::load(&context.mongodb).await.unwrap();

    #[cfg(feature = "tasks")]
    threads.push(tasks::run(
        context.mongodb.to_owned(),
        discord_clients.to_owned(),
        main_http.to_owned(),
    ));

    #[cfg(feature = "custom-clients")]
    threads.append(&mut discord_clients.start(context.to_owned()));

    #[cfg(feature = "gateway")]
    {
        use crate::gateway::shard::connect_shards;

        let run = tokio::spawn(connect_shards(
            (
                "main".to_string(),
                Arc::new(Client::new(discord_token.to_owned())),
            ),
            context.to_owned(),
        ));

        threads.push(run);
    }

    #[cfg(any(feature = "api", feature = "http-interactions"))]
    {
        #[cfg(feature = "http-interactions")]
        let public_key = {
            const INVALID_PUBLIC_KEY: &str = "PUBLIC_KEY provided in .env is invalid";
            let public_key = env_unwrap!("PUBLIC_KEY");
            let mut bytes_slice = [0; 32];
            let pbk_bytes = hex::decode(public_key.as_str()).expect(INVALID_PUBLIC_KEY);
            bytes_slice.copy_from_slice(&pbk_bytes);
            ed25519_dalek::VerifyingKey::from_bytes(&bytes_slice).expect(INVALID_PUBLIC_KEY)
        };

        let run = tokio::spawn(crate::server::listen(
            80,
            context,
            main_http,
            #[cfg(feature = "api")]
            discord_clients,
            #[cfg(feature = "http-interactions")]
            public_key,
        ));
        threads.push(run);
    }

    for thread in threads {
        // When threads panic runtime shows reasons in stdout so unwrap would only make output less readable
        thread.await.unwrap_or_else(|_| std::process::exit(1));
    }
}
