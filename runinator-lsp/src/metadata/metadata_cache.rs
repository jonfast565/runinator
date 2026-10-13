#[allow(unused_imports)]
use super::*;

pub struct MetadataCache {
    pub(super) source: Arc<dyn MetadataSource>,
    pub(super) snapshot: RwLock<MetadataSnapshot>,
}

impl MetadataCache {
    pub fn new(base_url: String) -> Result<Self, BoxError> {
        let client = AsyncApiClient::with_credentials(
            StaticLocator::new(base_url),
            runinator_platform::env::string("RUNINATOR_API_TOKEN"),
        )?;
        Ok(Self::with_source(Arc::new(client)))
    }

    pub fn with_source(source: Arc<dyn MetadataSource>) -> Self {
        Self {
            source,
            snapshot: RwLock::new(MetadataSnapshot::default()),
        }
    }

    /// fetch contracts and settings, retaining each last successful snapshot independently.
    pub async fn refresh(&self) {
        let (providers, settings, packages) = tokio::join!(
            self.source.providers(),
            self.source.settings(),
            self.source.packages(),
        );
        let Ok(mut snapshot) = self.snapshot.write() else {
            return;
        };

        if let Ok(providers) = providers {
            snapshot.providers = providers;
        }
        if let Ok(settings) = settings {
            snapshot.settings = settings;
        }
        if let Ok(packages) = packages {
            let options = runinator_rexrap::CompileOptions {
                packages,
                ..Default::default()
            };
            if options.package_version_providers().is_ok() {
                snapshot.packages = options.packages;
            }
        }
    }

    /// clone the current snapshot for use in a completion request.
    pub fn snapshot(&self) -> MetadataSnapshot {
        self.snapshot
            .read()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_default()
    }
}
