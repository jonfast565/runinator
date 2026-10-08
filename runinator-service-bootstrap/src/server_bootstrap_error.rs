use std::{error::Error, fmt};

use runinator_blob_core::BlobError;
use runinator_broker::BrokerBuildError;

/// Typed failure from shared resource construction. Executables map variants to their established
/// error dictionaries at their outer boundary.
#[derive(Debug)]
pub enum ServerBootstrapError {
    Process(Box<dyn Error + Send + Sync>),
    Broker(BrokerBuildError),
    Blob(BlobError),
    Database(Box<dyn Error + Send + Sync>),
}

impl fmt::Display for ServerBootstrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Process(error) => write!(f, "process startup: {error}"),
            Self::Broker(error) => write!(f, "broker startup: {error}"),
            Self::Blob(error) => write!(f, "blob store startup: {error}"),
            Self::Database(error) => write!(f, "database startup: {error}"),
        }
    }
}

impl Error for ServerBootstrapError {}
