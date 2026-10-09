//! Shared local and remote operations console.

use futures_util::{StreamExt, stream};
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    crossterm::{
        event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
};
use runinator_api::{AsyncApiClient, OrchestrationListQuery, StaticLocator};
use runinator_models::{
    adapter_control::{AdapterDeliveryRecord, AdapterPollAttempt},
    diagnostics::{RuntimeLogQuery, RuntimeLogRecord},
    ingress_control::ExternalIngressGateMode,
    local_runtime::LocalDashboardSnapshot,
    operating_profile::{RuntimeCapability, SystemProfileResponse},
    orchestration::AdapterDefinition,
    orchestration::OrchestrationBinding,
    pipelines::{Pipeline, PipelineRun, PipelineTrigger},
    provisioning::{NodeSpec, ProvisionedGroup, ScaleNodesRequest},
    replay::{ReplayOptions, ReplayVerdict},
    replicas::{ReplicaListResponse, ReplicaStatus},
    runs::{RunPage, RunPageRequest},
    schedules::TriggerFiringRecord,
    value::Value,
    workflows::{WorkflowDefinition, WorkflowRun, WorkflowTrigger, WorkflowTriggerKind},
};

mod form;
use form::{FormEditor, FormSubmission, LaunchForm, MissionLaunchForm, PipelineLaunchForm};
mod tab;
use tab::Tab;
mod schedule_entry;
use schedule_entry::ScheduleEntry;
mod progress_kind;
use progress_kind::ProgressKind;
mod progress_mode;
use progress_mode::ProgressMode;
mod progress_row;
use progress_row::ProgressRow;
mod run_filter;
mod run_history;
mod run_progress;
use run_progress::RunProgress;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Client = AsyncApiClient<StaticLocator>;

const REFRESH: Duration = Duration::from_secs(2);
const LOCAL_REFRESH: Duration = Duration::from_secs(1);

/// Ask for a server only when no existing CLI argument or environment setting selected one.
pub fn select_server(suggestion: Option<&str>) -> Result<String, Error> {
    let mut stdout = io::stdout();
    use std::io::Write;
    match suggestion.filter(|value| !value.trim().is_empty()) {
        Some(value) => write!(stdout, "Runinator server [{value}]: ")?,
        None => write!(stdout, "Runinator server URL: ")?,
    }
    stdout.flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    let value = value.trim();
    if value.is_empty() {
        if let Some(suggestion) = suggestion.filter(|value| !value.trim().is_empty()) {
            return Ok(suggestion.to_string());
        }
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a server URL is required").into());
    }
    Ok(value.to_string())
}

/// Run the shared operations console against an already authenticated API client.
pub async fn run(client: Client, server: impl Into<String>) -> Result<(), Error> {
    run_inner(client, server.into(), None).await
}

/// Run the operations console with an atomic local host snapshot augmenting API data.
pub async fn run_with_local_snapshot(
    client: Client,
    server: impl Into<String>,
    snapshot_path: impl Into<PathBuf>,
) -> Result<(), Error> {
    run_inner(client, server.into(), Some(snapshot_path.into())).await
}

async fn run_inner(
    client: Client,
    server: String,
    local_path: Option<PathBuf>,
) -> Result<(), Error> {
    let mut screen = OperationsScreen::enter()?;
    let mut state = State::new(client, server, local_path, None);
    let result = state.event_loop(&mut screen.terminal).await;
    screen.leave()?;
    result
}

mod input_mode;
use self::input_mode::InputMode;

mod confirm_action;
use self::confirm_action::ConfirmAction;

fn matches_query(value: &str, query: &str) -> bool {
    query.is_empty() || value.to_lowercase().contains(&query.to_lowercase())
}

fn append_json<T: serde::Serialize>(
    lines: &mut Vec<String>,
    label: &str,
    result: std::result::Result<T, runinator_api::ApiError>,
) {
    lines.push(format!("{label}:"));
    match result {
        Ok(value) => match serde_json::to_string_pretty(&value) {
            Ok(value) => lines.extend(value.lines().map(|line| format!("  {line}"))),
            Err(error) => lines.push(format!("  unable to render: {error}")),
        },
        Err(error) => lines.push(format!("  unavailable: {error}")),
    }
    lines.push(String::new());
}

fn read_local_snapshot(path: &Path) -> io::Result<LocalDashboardSnapshot> {
    let bytes = std::fs::read(path)?;
    serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

mod operations_screen;
use operations_screen::OperationsScreen;

mod action;
mod event_loop;
mod interaction;
mod interface;
mod operation_job;
mod refresh_result;
use crate::screen_layout;
mod state;
mod view_filters;
use crate::theme;
use state::State;

#[cfg(test)]
mod operations_test_server;
