use std::sync::{Arc, mpsc::Receiver};

use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionEvent;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::ProviderTerminalControl;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;

use runinator_platform::cancellation_token::CancellationToken;

mod provider_event_sink;
pub use provider_event_sink::ProviderEventSink;

mod provider;
pub use provider::Provider;
