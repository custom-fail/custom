#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
use crate::application::Application;
use crate::{
    all_macro,
    database::{mongodb::MongoDBConnection, redis::RedisConnection},
    env_unwrap,
};
all_macro!(
    cfg(feature = "api");
    use twilight_model::id::Id;
    use twilight_model::id::marker::ApplicationMarker;
);

all_macro!(
    cfg(any(feature = "gateway", feature = "custom-clients"));
    use crate::bucket::Bucket;
    use crate::links::ScamLinks;
);

pub struct Context {
    #[cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ))]
    pub application: Application,
    pub mongodb: MongoDBConnection,
    pub redis: RedisConnection,
    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub scam_domains: ScamLinks,
    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub bucket: Bucket,
    #[cfg(feature = "api")]
    pub application_id: Id<ApplicationMarker>,
}

impl Context {
    pub async fn new(#[cfg(feature = "api")] application_id: Id<ApplicationMarker>) -> Self {
        let mongodb_uri = env_unwrap!("MONGODB_URI");
        let redis_url = env_unwrap!("REDIS_URL");

        let mongodb = MongoDBConnection::connect(mongodb_uri).await.unwrap();
        let redis = RedisConnection::connect(redis_url).unwrap();

        #[cfg(any(feature = "gateway", feature = "custom-clients"))]
        let scam_domains = ScamLinks::new()
            .await
            .expect("Cannot load scam links manager");
        #[cfg(any(feature = "gateway", feature = "custom-clients"))]
        scam_domains.connect();

        #[cfg(any(feature = "gateway", feature = "custom-clients"))]
        let bucket: Bucket = Default::default();

        #[cfg(any(
            feature = "gateway",
            feature = "custom-clients",
            feature = "http-interactions"
        ))]
        let application = Application::new();

        Self {
            mongodb,
            redis,
            #[cfg(any(feature = "gateway", feature = "custom-clients"))]
            scam_domains,
            #[cfg(any(feature = "gateway", feature = "custom-clients"))]
            bucket,
            #[cfg(any(
                feature = "gateway",
                feature = "custom-clients",
                feature = "http-interactions"
            ))]
            application,
            #[cfg(feature = "api")]
            application_id,
        }
    }
}
