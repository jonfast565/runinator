use runinator_api::capabilities::*;

/// Control-plane capabilities required by provider-effect execution.
pub trait WorkerControlPlane:
    FunctionArtifactSource
    + FunctionExportResolver
    + RunSecretReader
    + RunFileSource
    + ExecutionProfileSource
    + ArtifactContentUploader
    + WorkspaceObjectTransport
    + WorkspaceCheckoutClient
    + IdempotencyClient
{
}

impl<
    T: FunctionArtifactSource
        + FunctionExportResolver
        + RunSecretReader
        + RunFileSource
        + ExecutionProfileSource
        + ArtifactContentUploader
        + WorkspaceObjectTransport
        + WorkspaceCheckoutClient
        + IdempotencyClient,
> WorkerControlPlane for T
{
}
