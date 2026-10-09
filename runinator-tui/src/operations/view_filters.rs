use super::*;
use runinator_models::{local_runtime::LocalRuntimeComponentSnapshot, replicas::ReplicaRecord};

impl State {
    pub(super) fn filtered_local_components(&self) -> Vec<&LocalRuntimeComponentSnapshot> {
        self.local_snapshot
            .iter()
            .flat_map(|snapshot| &snapshot.components)
            .filter(|component| {
                matches_query(
                    &format!("{} {} {}", component.id, component.kind, component.status),
                    &self.query,
                )
            })
            .collect()
    }

    pub(super) fn filtered_replicas(&self) -> Vec<&ReplicaRecord> {
        self.replicas
            .iter()
            .flat_map(|response| &response.replicas)
            .filter(|replica| {
                matches_query(
                    &format!(
                        "{} {} {} {:?}",
                        replica.instance_id,
                        replica.display_name.as_deref().unwrap_or_default(),
                        replica.replica_type.as_str(),
                        replica.status
                    ),
                    &self.query,
                )
            })
            .collect()
    }

    pub(super) fn adapter_summary(&self, adapter: &AdapterDefinition) -> Option<&Value> {
        self.adapter_health
            .as_array()
            .into_iter()
            .flatten()
            .find(|summary| {
                summary
                    .get("adapter")
                    .and_then(|value| value.get("id"))
                    .and_then(Value::as_str)
                    .is_some_and(|id| id == adapter.id.to_string())
            })
    }

    pub(super) fn adapter_state(&self, adapter: &AdapterDefinition) -> &str {
        if !adapter.enabled {
            return "disabled";
        }
        self.adapter_summary(adapter)
            .and_then(|summary| summary.get("state"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
    }

    pub(super) fn filtered_adapters(&self) -> Vec<&AdapterDefinition> {
        self.adapters
            .iter()
            .filter(|adapter| {
                matches_query(
                    &format!(
                        "{} {} {} {}",
                        adapter.id,
                        adapter.name,
                        adapter.kind,
                        self.adapter_state(adapter)
                    ),
                    &self.query,
                )
            })
            .collect()
    }
}
