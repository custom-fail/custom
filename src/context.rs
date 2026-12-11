use crate::{
    all_macro, application::Application, assets::AssetsManager, database::Database, env_unwrap,
};
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

all_macro!(
    cfg(feature = "gateway");
    use crate::bucket::Bucket;
    use crate::links::ScamLinks;
);

pub struct Context {
    pub application: Application,
    pub assets: AssetsManager,
    pub db: Database,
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
        let assets = AssetsManager::new().await;

        #[cfg(feature = "gateway")]
        let scam_domains = ScamLinks::new()
            .await
            .expect("Cannot load scam links manager");
        #[cfg(feature = "gateway")]
        scam_domains.connect();

        #[cfg(feature = "gateway")]
        let bucket: Bucket = Default::default();

        let application = Application::new();

        Self {
            db,
            assets,
            #[cfg(feature = "gateway")]
            scam_domains,
            #[cfg(feature = "gateway")]
            bucket,
            application,
            application_id,
        }
    }
}
