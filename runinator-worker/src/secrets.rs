use runinator_models::settings::SecretReference as SecretRef;
use std::collections::{BTreeSet, HashMap};

use runinator_api::capabilities::{CapabilityError, CapabilityErrorKind, RunSecretReader};
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use uuid::Uuid;

/// whether a secret-resolution failure is transient (web service unreachable, 5xx, discovery) and
/// worth a redelivery, rather than a definitive rejection of the reference itself (4xx, malformed
/// configuration) that should fail the action.
pub(crate) fn is_transient_secret_error(err: &SendableError) -> bool {
    err.downcast_ref::<CapabilityError>()
        .is_some_and(CapabilityError::is_transient)
}

pub(crate) async fn resolve_secret_refs(
    api_client: &dyn RunSecretReader,
    workflow_run_id: Uuid,
    parameters: Value,
) -> Result<Value, SendableError> {
    let mut refs = BTreeSet::new();
    collect_secret_refs(&parameters, &mut refs);
    if refs.is_empty() {
        return Ok(parameters);
    }

    tracing::debug!(count = refs.len(), "resolving action secret reference(s)");
    let mut secrets = HashMap::new();
    for secret_ref in refs {
        // never log the secret value itself; scope/name identify the reference, not its contents.
        let secret = match secret_ref.id {
            Some(id) => {
                api_client
                    .fetch_credential_by_id_for_run(id, workflow_run_id)
                    .await
            }
            None => Err(CapabilityError::new(
                CapabilityErrorKind::InvalidResponse,
                "workflow secret reference was not admitted with a resource UUID",
            )),
        }
        .map_err(|err| {
            tracing::warn!(
                id = ?secret_ref.id,
                scope = %secret_ref.scope,
                name = %secret_ref.name,
                "failed to fetch credential: {}",
                err
            );
            Box::new(err) as SendableError
        })?;
        secrets.insert(secret_ref, secret);
    }

    Ok(replace_secret_refs(parameters, &secrets))
}

fn collect_secret_refs(value: &Value, refs: &mut BTreeSet<SecretRef>) {
    match value {
        Value::String(raw) => {
            if let Some(secret_ref) = parse_secret_ref(raw) {
                refs.insert(secret_ref);
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_secret_refs(value, refs);
            }
        }
        Value::Object(object) => {
            for value in object.values() {
                collect_secret_refs(value, refs);
            }
        }
        _ => {}
    }
}

fn replace_secret_refs(value: Value, secrets: &HashMap<SecretRef, String>) -> Value {
    match value {
        Value::String(raw) => parse_secret_ref(&raw)
            .and_then(|secret_ref| secrets.get(&secret_ref).cloned())
            .map(Value::String)
            .unwrap_or(Value::String(raw)),
        Value::Array(values) => Value::Array(
            values
                .into_iter()
                .map(|value| replace_secret_refs(value, secrets))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, value)| (key, replace_secret_refs(value, secrets)))
                .collect(),
        ),
        other => other,
    }
}

fn parse_secret_ref(raw: &str) -> Option<SecretRef> {
    SecretRef::parse(raw)
}

#[cfg(test)]
#[path = "secret_resolution_tests.rs"]
mod secret_resolution_tests;
