use std::sync::Arc;

use runinator_broker::{
    BrokerBuildError, BrokerClientConfig, BrokerConsumerProfile, build_broker_client,
};
use runinator_broker_core::{Broker, BrokerError};
use runinator_platform::errors::RuntimeError;
use runinator_platform::errors::SendableError;

use crate::config;

/// Compatibility name for the shared native broker configuration.
pub use runinator_broker::BrokerClientConfig as BrokerConfig;

impl config::Config {
    /// The broker-relevant slice of this worker's full CLI config, for [`build_broker`].
    pub fn broker_config(&self) -> BrokerClientConfig {
        self.broker_client_config()
    }
}

pub async fn build_broker(config: &BrokerClientConfig) -> Result<Arc<dyn Broker>, SendableError> {
    build_broker_client(config, BrokerConsumerProfile::Worker)
        .await
        .map_err(map_build_error)
}

fn map_build_error(err: BrokerBuildError) -> SendableError {
    match &err {
        BrokerBuildError::InvalidEndpoint { message, .. } => {
            crate::errors::BROKER_INVALID_ENDPOINT.error(message)
        }
        BrokerBuildError::UnknownBackend(backend) => {
            crate::errors::BROKER_UNKNOWN_BACKEND.error(backend)
        }
        BrokerBuildError::Backend { backend, message } if backend == "kafka" => {
            crate::errors::BROKER_KAFKA.error(message)
        }
        BrokerBuildError::Backend { backend, message } if backend == "rabbitmq" => {
            crate::errors::BROKER_RABBITMQ.error(message)
        }
        BrokerBuildError::Backend { message, .. } if message.contains("feature is not enabled") => {
            crate::errors::BROKER_FEATURE_DISABLED.error(message)
        }
        BrokerBuildError::Capability { message, .. } => broker_error(
            "workflow_results",
            BrokerError::WorkflowEffectsUnsupported(message.clone()),
        ),
        _ => Box::new(err),
    }
}

pub(crate) fn broker_error(context: &'static str, err: BrokerError) -> SendableError {
    // keep the per-context dotted key for back-compat while rendering the numbered code.
    let descriptor = crate::errors::BROKER_OPERATION;
    Box::new(RuntimeError::new(
        format!("worker.broker.{context}"),
        format!(
            "{} - {}: {context}: {err}",
            descriptor.code, descriptor.summary
        ),
    ))
}
