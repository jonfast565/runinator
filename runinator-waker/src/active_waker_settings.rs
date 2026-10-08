use std::sync::{Arc, RwLock};

use runinator_broker_core::WakeCommand;
use runinator_models::{server_settings::WakerSettings, value::Value};
use tracing::info;

use crate::config::Config;

#[derive(Debug, Clone)]
pub struct ActiveWakerSettings {
    pub values: WakerSettings,
    pub source: &'static str,
}

pub type SharedWakerSettings = Arc<RwLock<ActiveWakerSettings>>;

pub fn runtime_settings(config: &Config) -> SharedWakerSettings {
    Arc::new(RwLock::new(ActiveWakerSettings {
        values: WakerSettings {
            max_concurrent_wakes: config.max_concurrent_wakes as u64,
            max_wake_sleep_seconds: config.max_wake_sleep_seconds,
        },
        source: "process",
    }))
}

pub fn attributes_with_waker_settings(base: &Value, settings: &SharedWakerSettings) -> Value {
    let mut attributes = base.clone();
    let active = settings
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(values) = attributes.as_object_mut() else {
        return attributes;
    };
    values.insert(
        "max_concurrent_wakes".into(),
        Value::from(active.values.max_concurrent_wakes),
    );
    values.insert(
        "max_wake_sleep_seconds".into(),
        Value::from(active.values.max_wake_sleep_seconds),
    );
    values.insert(
        "waker_settings_source".into(),
        Value::String(active.source.into()),
    );
    attributes
}

pub(crate) fn apply_server_settings(settings: &SharedWakerSettings, command: &WakeCommand) {
    let Some(next) = command.waker_settings().cloned() else {
        return;
    };
    let mut active = settings
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if active.values == next && active.source == "server" {
        return;
    }

    active.values = next;
    active.source = "server";
    runinator_tui::gauge(
        "waker",
        "wake capacity",
        active.values.max_concurrent_wakes as i64,
    );
    info!(
        max_concurrent_wakes = active.values.max_concurrent_wakes,
        max_wake_sleep_seconds = active.values.max_wake_sleep_seconds,
        "applied server waker settings"
    );
}

#[cfg(test)]
#[path = "active_waker_settings_tests.rs"]
mod tests;
