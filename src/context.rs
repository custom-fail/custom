use crate::permissions::PermissionsCache;
use crate::{all_macro, application::Application, database::Database, env_unwrap};
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

all_macro!(
    cfg(feature = "gateway");
    use crate::bucket::Bucket;
    use crate::links::ScamLinks;
);

pub struct Context {
    pub application: Application,
    pub db: Database,
    pub permissions: PermissionsCache,
    #[cfg(feature = "gateway")]
    pub scam_domains: ScamLinks,
    #[cfg(feature = "gateway")]
    pub bucket: Bucket,
    pub application_id: Id<ApplicationMarker>,
}

impl Context {
    pub async fn new(application_id: Id<ApplicationMarker>) -> Self {
        let database_url = env_unwrap!("DATABASE_URL");
        let db = Database::connect(database_url).await.unwrap();
        crate::message_packs::init(&db).await;

        #[cfg(feature = "gateway")]
        let scam_domains = ScamLinks::new()
            .await
            .expect("Cannot load scam links manager");
        #[cfg(feature = "gateway")]
        scam_domains.connect();

        #[cfg(feature = "gateway")]
        let bucket: Bucket = Default::default();

        let application = Application::new();
        let permissions = PermissionsCache::new();

        Self {
            db,
            permissions,
            #[cfg(feature = "gateway")]
            scam_domains,
            #[cfg(feature = "gateway")]
            bucket,
            application,
            application_id,
        }
    }
}
