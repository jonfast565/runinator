use runinator_api::capabilities::*;

/// Control-plane capabilities required by provider-effect execution.
pub trait WorkerControlPlane:
    PackageArtifactSource
    + PackageExportResolver
    + ExecutionPolicySource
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
    T: PackageArtifactSource
        + PackageExportResolver
        + ExecutionPolicySource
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
