use runinator_models::local_runtime::{
    LocalDashboardSnapshot, LocalRuntimeComponentSnapshot, LocalRuntimeHostKind,
    LocalRuntimeSnapshot,
};
use runinator_platform::{app_data, env, errors::SendableError};
use runinator_ws_runtime::local_runtime_status_source::LocalRuntimeStatusSource;
use std::path::PathBuf;

pub struct FileRuntimeStatusSource {
    supervisor_path: PathBuf,
    standalone_path: PathBuf,
}
impl FileRuntimeStatusSource {
    pub fn from_env() -> Self {
        Self {
            supervisor_path: env::path("RUNINATOR_SUPERVISOR_STATE_PATH").unwrap_or_else(|| {
                app_data::default_supervisor_state_dir()
                    .map(|path| path.join("state.json"))
                    .unwrap_or_else(|_| PathBuf::from("supervisor/state.json"))
            }),
            standalone_path: env::path("RUNINATOR_STANDALONE_DASHBOARD_PATH").unwrap_or_else(
                || {
                    app_data::app_data_path("standalone/dashboard.json")
                        .unwrap_or_else(|_| PathBuf::from("standalone/dashboard.json"))
                },
            ),
        }
    }
    pub fn with_paths(supervisor_path: PathBuf, standalone_path: PathBuf) -> Self {
        Self {
            supervisor_path,
            standalone_path,
        }
    }
}

#[async_trait::async_trait]
impl LocalRuntimeStatusSource for FileRuntimeStatusSource {
    async fn supervisor_status(&self) -> Result<serde_json::Value, SendableError> {
        let path = self.supervisor_path.clone();
        tokio::task::spawn_blocking(move || {
            if !path.exists() {
                return Ok(
                    serde_json::json!({"configured": false, "path": path.display().to_string()}),
                );
            }
            let snapshot = runinator_supervisor::snapshot::read_snapshot(&path)?;
            let mut body = serde_json::to_value(snapshot)?;
            body["configured"] = true.into();
            Ok(body)
        })
        .await
        .map_err(|error| -> SendableError { Box::new(error) })?
    }
    async fn local_runtime_status(&self) -> Result<serde_json::Value, SendableError> {
        let standalone_path = self.standalone_path.clone();
        let supervisor_path = self.supervisor_path.clone();
        tokio::task::spawn_blocking(move || {
            let snapshot = if let Ok(data) = std::fs::read_to_string(standalone_path)
                && let Ok(snapshot) = serde_json::from_str::<LocalDashboardSnapshot>(&data)
            {
                Some(LocalRuntimeSnapshot {
                    host_kind: snapshot.host_kind,
                    pid: snapshot.pid,
                    started_at: snapshot.started_at,
                    updated_at: snapshot.updated_at,
                    components: snapshot.components,
                })
            } else if let Ok(snapshot) =
                runinator_supervisor::snapshot::read_snapshot(&supervisor_path)
            {
                Some(LocalRuntimeSnapshot {
                    host_kind: LocalRuntimeHostKind::Supervisor,
                    pid: snapshot.supervisor_pid,
                    started_at: snapshot.started_at,
                    updated_at: snapshot.updated_at,
                    components: snapshot
                        .processes
                        .into_iter()
                        .map(|process| LocalRuntimeComponentSnapshot {
                            id: process.name,
                            kind: "process".into(),
                            status: process.status,
                            restarts: process.restarts,
                            uptime_seconds: process.uptime_seconds,
                            last_error: process.last_error,
                        })
                        .collect(),
                })
            } else {
                None
            };
            let Some(snapshot) = snapshot else {
                return Ok(serde_json::json!({"configured": false}));
            };
            let mut body = serde_json::to_value(snapshot)?;
            body["configured"] = true.into();
            Ok(body)
        })
        .await
        .map_err(|error| -> SendableError { Box::new(error) })?
    }
}
