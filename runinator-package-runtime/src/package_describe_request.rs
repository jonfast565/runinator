use crate::InvocationRequest;

/// Explicit Python metadata discovery runs source under the ordinary preparation/deadline boundary.
#[derive(Debug, Clone)]
pub struct PackageDescribeRequest {
    pub invocation: InvocationRequest,
    pub module: String,
    pub name: String,
    pub namespace: String,
    pub provider: Option<String>,
}
