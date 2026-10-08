use std::{
    fs,
    io::{self, IsTerminal, Write},
    thread,
    time::Duration,
};

use chrono::{DateTime, Utc};
use runinator_models::local_runtime::{LocalDashboardSnapshot, LocalRuntimeComponentSnapshot};
use serde::Serialize;

use crate::{DynError, config::StandaloneConfig};

#[derive(Serialize)]
pub struct StatusReport {
    pub state: &'static str,
    pub edition: &'static str,
    pub host: Option<String>,
    pub pid: Option<u32>,
    pub uptime_seconds: Option<i64>,
    pub updated_at: Option<String>,
    pub snapshot_age_seconds: Option<i64>,
    pub running: usize,
    pub starting: usize,
    pub degraded: usize,
    pub stopped: usize,
    pub restarts: u32,
    pub api_url: String,
    pub broker_url: String,
    pub blob_url: String,
    pub adapter_url: String,
    pub log_location: String,
    pub components: Vec<LocalRuntimeComponentSnapshot>,
}

impl StatusReport {
    fn read(config: &StandaloneConfig) -> Result<Self, DynError> {
        let path = config.state_dir.join("dashboard.json");
        let snapshot = if path.exists() {
            Some(serde_json::from_slice::<LocalDashboardSnapshot>(
                &fs::read(path)?,
            )?)
        } else {
            None
        };
        Ok(Self::from_snapshot(config, snapshot))
    }

    fn from_snapshot(config: &StandaloneConfig, snapshot: Option<LocalDashboardSnapshot>) -> Self {
        let age = snapshot.as_ref().and_then(|snapshot| {
            DateTime::parse_from_rfc3339(&snapshot.updated_at)
                .ok()
                .map(|updated| {
                    Utc::now()
                        .signed_duration_since(updated)
                        .num_seconds()
                        .max(0)
                })
        });
        let uptime = snapshot.as_ref().and_then(|snapshot| {
            DateTime::parse_from_rfc3339(&snapshot.started_at)
                .ok()
                .map(|started| {
                    Utc::now()
                        .signed_duration_since(started)
                        .num_seconds()
                        .max(0)
                })
        });
        let components = snapshot
            .as_ref()
            .map_or_else(Vec::new, |snapshot| snapshot.components.clone());
        let running = components
            .iter()
            .filter(|component| component.status == "running")
            .count();
        let starting = components
            .iter()
            .filter(|component| component.status == "starting")
            .count();
        let degraded = components
            .iter()
            .filter(|component| matches!(component.status.as_str(), "failed" | "backoff"))
            .count();
        let stopped = components
            .iter()
            .filter(|component| component.status == "stopped")
            .count();
        let restarts = components.iter().map(|component| component.restarts).sum();
        let state = match &snapshot {
            None => "unavailable",
            Some(snapshot) if !runinator_platform::process::is_process_running(snapshot.pid) => {
                "stopped"
            }
            Some(_) if age.is_none_or(|seconds| seconds > 3) => "stale",
            Some(_) if degraded > 0 => "degraded",
            Some(_) => "running",
        };
        let edition = match snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.active_profile)
        {
            Some(runinator_models::operating_profile::OperatingProfile::Personal) => "Personal",
            Some(runinator_models::operating_profile::OperatingProfile::Team) => "Team",
            Some(runinator_models::operating_profile::OperatingProfile::Distributed) => {
                "Distributed"
            }
            None => "Unknown",
        };
        Self {
            state,
            edition,
            host: snapshot.as_ref().map(|snapshot| snapshot.host_id.clone()),
            pid: snapshot.as_ref().map(|snapshot| snapshot.pid),
            uptime_seconds: uptime,
            updated_at: snapshot
                .as_ref()
                .map(|snapshot| snapshot.updated_at.clone()),
            snapshot_age_seconds: age,
            running,
            starting,
            degraded,
            stopped,
            restarts,
            api_url: format!("http://127.0.0.1:{}", config.api_port),
            broker_url: format!("tcp://127.0.0.1:{}", config.broker_port),
            blob_url: format!("http://127.0.0.1:{}", config.blob_port),
            adapter_url: format!("http://127.0.0.1:{}", config.adapter_port),
            log_location: snapshot.map_or_else(
                || {
                    config
                        .state_dir
                        .join("standalone.log")
                        .display()
                        .to_string()
                },
                |snapshot| snapshot.log_location,
            ),
            components,
        }
    }

    fn render_human(&self) {
        println!("Runinator ({}) - Standalone · {}", self.edition, self.state);
        println!(
            "Host: {} · PID: {} · uptime: {}s",
            self.host.as_deref().unwrap_or("unknown"),
            self.pid.map_or_else(|| "-".into(), |pid| pid.to_string()),
            self.uptime_seconds.unwrap_or_default()
        );
        println!(
            "Updated: {} · snapshot age: {}s",
            self.updated_at.as_deref().unwrap_or("never"),
            self.snapshot_age_seconds.unwrap_or_default()
        );
        println!(
            "Components: {} running · {} starting · {} degraded · {} stopped · {} restarts",
            self.running, self.starting, self.degraded, self.stopped, self.restarts
        );
        println!("API: {} · broker: {}", self.api_url, self.broker_url);
        println!("Blob: {} · adapter: {}", self.blob_url, self.adapter_url);
        println!("Logs: {}", self.log_location);
        for component in &self.components {
            println!(
                "{:<42} {:<14} {:<10} up={}s restarts={}{}",
                component.id,
                component.kind,
                component.status,
                component.uptime_seconds.unwrap_or_default(),
                component.restarts,
                component
                    .last_error
                    .as_ref()
                    .map(|error| format!(" error={error}"))
                    .unwrap_or_default()
            );
        }
    }
}

pub fn show(config: &StandaloneConfig, watch: bool, json: bool) -> Result<(), DynError> {
    loop {
        let report = StatusReport::read(config)?;
        if watch && !json && io::stdout().is_terminal() {
            print!("\x1b[2J\x1b[H");
        }
        if json {
            println!("{}", serde_json::to_string(&report)?);
        } else {
            report.render_human();
        }
        io::stdout().flush()?;
        if !watch {
            return Ok(());
        }
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
