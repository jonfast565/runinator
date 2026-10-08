//! Materialize VM file descriptors for a provider action.
//!
//! Providers receive a portable descriptor plus a transient `local_path`; they never need object
//! store credentials and cannot use a descriptor to fetch a different object's bytes.

use std::path::Path;

use runinator_api::capabilities::RunFileSource;
use runinator_hash::sha256_hex;
use runinator_models::files::FileDescriptor;
use runinator_models::files::with_local_path;
use runinator_models::value::Map;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_platform::validation::validate_relative_path;
use uuid::Uuid;

pub async fn materialize(
    client: &dyn RunFileSource,
    effect_id: Uuid,
    workflow_run_id: Uuid,
    value: Value,
) -> Result<Value, SendableError> {
    let root = std::env::temp_dir()
        .join("runinator-worker-files")
        .join(effect_id.to_string());
    materialize_value(client, &root, workflow_run_id, value).await
}

async fn materialize_value(
    client: &dyn RunFileSource,
    root: &Path,
    workflow_run_id: Uuid,
    value: Value,
) -> Result<Value, SendableError> {
    if let Ok(descriptor) = FileDescriptor::from_value(&value) {
        return materialize_file(client, root, workflow_run_id, &descriptor).await;
    }
    match value {
        Value::Array(values) => {
            let mut materialized = Vec::with_capacity(values.len());
            for value in values {
                materialized
                    .push(Box::pin(materialize_value(client, root, workflow_run_id, value)).await?);
            }
            Ok(Value::Array(materialized))
        }
        Value::Object(values) => {
            let mut materialized = Map::new();
            for (key, value) in values {
                materialized.insert(
                    key,
                    Box::pin(materialize_value(client, root, workflow_run_id, value)).await?,
                );
            }
            Ok(Value::Object(materialized))
        }
        value => Ok(value),
    }
}

async fn materialize_file(
    client: &dyn RunFileSource,
    root: &Path,
    workflow_run_id: Uuid,
    descriptor: &FileDescriptor,
) -> Result<Value, SendableError> {
    validate_relative_path(&descriptor.path).map_err(|message| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            message,
        )) as SendableError
    })?;
    let bytes = client
        .download_workflow_file_for_run(descriptor.id, workflow_run_id)
        .await?;
    let digest = sha256_hex(&bytes);
    if !digest.eq_ignore_ascii_case(&descriptor.sha256) {
        return Err(Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "workflow file {} did not match its declared sha256",
                descriptor.path
            ),
        )));
    }
    let target = root.join(&descriptor.path);
    let parent = target.parent().ok_or_else(|| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workflow file path has no parent",
        )) as SendableError
    })?;
    tokio::fs::create_dir_all(parent).await?;
    tokio::fs::write(&target, bytes).await?;
    Ok(with_local_path(
        descriptor,
        target.to_string_lossy().into_owned(),
    ))
}

#[cfg(test)]
#[path = "file_inputs_tests.rs"]
mod file_inputs_tests;
