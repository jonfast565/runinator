use runinator_broker::build_broker_client;
use runinator_observability::startup::ProcessResources;

use crate::{
    BlobRequest, BrokerClientConfig, BrokerConsumerProfile, DatabaseRequest, DatabaseResource,
    ServerBootstrapError, ServerResources,
};

/// Selects exactly the shared resources a server needs before creating them.
pub struct ServerResourcesBuilder {
    pub(super) name: String,
    pub(super) broker: Option<(BrokerClientConfig, BrokerConsumerProfile)>,
    pub(super) blobs: Option<BlobRequest>,
    pub(super) database: Option<DatabaseRequest>,
}

impl ServerResourcesBuilder {
    pub(super) fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            broker: None,
            blobs: None,
            database: None,
        }
    }

    pub fn broker(mut self, config: BrokerClientConfig, profile: BrokerConsumerProfile) -> Self {
        self.broker = Some((config, profile));
        self
    }

    pub fn blobs(mut self, request: BlobRequest) -> Self {
        self.blobs = Some(request);
        self
    }

    pub fn database(mut self, request: DatabaseRequest) -> Self {
        self.database = Some(request);
        self
    }

    pub async fn build(self) -> Result<ServerResources, ServerBootstrapError> {
        let process = ProcessResources::start(&self.name).map_err(ServerBootstrapError::Process)?;
        let broker = match self.broker {
            Some((config, profile)) => Some(
                build_broker_client(&config, profile)
                    .await
                    .map_err(ServerBootstrapError::Broker)?,
            ),
            None => None,
        };
        let blobs = match self.blobs {
            Some(request) => Some(request.build().await?),
            None => None,
        };
        let database = match self.database {
            Some(request) => Some(DatabaseResource::resolve(request).await?),
            None => None,
        };
        Ok(ServerResources {
            process,
            broker,
            blobs,
            database,
        })
    }
}

#[cfg(test)]
#[path = "server_resources_builder_tests.rs"]
mod server_resources_builder_tests;
