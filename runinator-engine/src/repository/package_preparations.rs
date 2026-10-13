use crate::services::ReplicaRegistry;
use runinator_models::{
    packages::{PackageDetail, PackageWorkerPreparation},
    replicas::{AgentStatusReport, ReplicaKind, ReplicaRecord, ReplicaStatus},
};
use runinator_platform::errors::SendableError;
use runinator_store::roles::ReplicaStore;
use std::sync::Arc;
use uuid::Uuid;

/// Select package-authorized observations from authenticated replica snapshots.
pub async fn package_preparations<T: ReplicaStore + runinator_store::EngineStore>(
    store: Arc<T>,
    detail: &PackageDetail,
    org_id: Option<Uuid>,
) -> Result<Vec<PackageWorkerPreparation>, SendableError> {
    let replicas = ReplicaRegistry::new(store)
        .list(Some(ReplicaKind::Worker), None)
        .await?;
    Ok(observations_for_package(replicas.replicas, detail, org_id))
}

pub(crate) fn observations_for_package(
    replicas: Vec<ReplicaRecord>,
    detail: &PackageDetail,
    org_id: Option<Uuid>,
) -> Vec<PackageWorkerPreparation> {
    replicas
        .into_iter()
        .filter(|replica| {
            replica.registered_by_org_id.is_none() || replica.registered_by_org_id == org_id
        })
        .flat_map(|replica| {
            let report = replica
                .attributes
                .get("status")
                .and_then(|value| value.decode::<AgentStatusReport>().ok());
            report
                .into_iter()
                .flat_map(|report| report.package_preparations.into_iter().take(128))
                .filter(|observation| {
                    observation.binding.package_id == detail.package.id
                        && detail.versions.iter().any(|version| {
                            version.id == observation.binding.version_id
                                && version.version == observation.binding.version
                                && version.artifact_digest == observation.binding.artifact_digest
                        })
                })
                .map(move |observation| PackageWorkerPreparation {
                    replica_id: replica.replica_id,
                    runtime_id: replica.runtime_id.clone(),
                    worker_name: replica
                        .display_name
                        .clone()
                        .unwrap_or_else(|| replica.instance_id.clone()),
                    last_heartbeat_at: replica.last_heartbeat_at,
                    stale: replica.status != ReplicaStatus::Live || replica.kicked_at.is_some(),
                    observation,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
#[path = "package_preparations_tests.rs"]
mod tests;
