//! Shared organization-aware lifecycle for config and secret settings.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use runinator_models::bundles::SettingBundleEntry;
use runinator_models::bundles::SettingsBundle;
use runinator_models::settings::SettingBinding;
use runinator_models::settings::SettingKind;
use runinator_models::settings::SettingRecord;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, IngressStore, SettingStore},
};
use uuid::Uuid;

/// Complete input for one config/secret lifecycle operation.
mod setting_operations;
pub use setting_operations::SettingOperations;

mod setting_configuration;
pub use setting_configuration::SettingConfiguration;
