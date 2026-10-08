//! Durable correlated orchestration bindings and their reducer outboxes.

use std::collections::BTreeMap;
use std::future::Future;

use chrono::{DateTime, Utc};
use runinator_models::orchestration::AdapterAuthentication;
use runinator_models::orchestration::AdapterDefinition;
use runinator_models::orchestration::AdapterPollStatus;
use runinator_models::orchestration::AdapterRevision;
use runinator_models::orchestration::AdapterTransport;
use runinator_models::orchestration::ExternalOperation;
use runinator_models::orchestration::ExternalOperationStatus;
use runinator_models::orchestration::NewOrchestrationBinding;
use runinator_models::orchestration::OrchestrationBinding;
use runinator_models::orchestration::OrchestrationCommand;
use runinator_models::orchestration::OrchestrationCorrelationAlias;
use runinator_models::orchestration::OrchestrationEpoch;
use runinator_models::orchestration::OrchestrationEventReduction;
use runinator_models::orchestration::OrchestrationEvidence;
use runinator_models::orchestration::OrchestrationPendingIntent;
use runinator_models::orchestration::OrchestrationStatus;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use uuid::Uuid;

/// Owns binding CAS, reducer leasing, immutable reductions/epochs, and the command outbox.
mod orchestration_binding_update;
pub use orchestration_binding_update::OrchestrationBindingUpdate;

mod orchestration_binding_filter;
pub use orchestration_binding_filter::OrchestrationBindingFilter;

mod new_orchestration_epoch;
pub use new_orchestration_epoch::NewOrchestrationEpoch;

mod new_orchestration_correlation_alias;
pub use new_orchestration_correlation_alias::NewOrchestrationCorrelationAlias;

mod new_orchestration_command;
pub use new_orchestration_command::NewOrchestrationCommand;

mod new_adapter_definition;
pub use new_adapter_definition::NewAdapterDefinition;

mod new_adapter_revision;
pub use new_adapter_revision::NewAdapterRevision;

mod adapter_poll_dispatch;
pub use adapter_poll_dispatch::AdapterPollDispatch;

mod external_operation_update;
pub use external_operation_update::ExternalOperationUpdate;

mod orchestration_store;
pub use orchestration_store::OrchestrationStore;
