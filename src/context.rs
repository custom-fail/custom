use crate::{all_macro, database::Database, env_unwrap};

all_macro!(
    cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ));
    use crate::application::Application;
    use crate::commands::permissions::PermissionsCache;
);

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
    pub db: Database,
    #[cfg(any(
        feature = "gateway",
        feature = "custom-clients",
        feature = "http-interactions"
    ))]
    pub permissions: PermissionsCache,
    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub scam_domains: ScamLinks,
    #[cfg(any(feature = "gateway", feature = "custom-clients"))]
    pub bucket: Bucket,
    #[cfg(feature = "api")]
    pub application_id: Id<ApplicationMarker>,
}

impl Context {
    pub async fn new(#[cfg(feature = "api")] application_id: Id<ApplicationMarker>) -> Self {
        let database_url = env_unwrap!("DATABASE_URL");
        let db = Database::connect(database_url).await.unwrap();
        crate::message_packs::init(&db).await;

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
        #[cfg(any(
            feature = "gateway",
            feature = "custom-clients",
            feature = "http-interactions"
        ))]
        let permissions = PermissionsCache::new();

        Self {
            db,
            #[cfg(any(
                feature = "gateway",
                feature = "custom-clients",
                feature = "http-interactions"
            ))]
            permissions,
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
