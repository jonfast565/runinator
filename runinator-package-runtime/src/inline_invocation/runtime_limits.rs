use runinator_models::value::Map;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;

use super::optional_object;
use crate::errors::INVALID_REQUEST as INVALID_CODE;

#[derive(Debug, Clone)]
pub(super) struct RuntimeLimits {
    pub(super) memory_mb: i64,
    pub(super) cpu_millis: i64,
    pub(super) pids: i64,
    pub(super) tmpfs_mb: i64,
    pub(super) max_output_bytes: usize,
}

impl RuntimeLimits {
    pub(super) fn parse(value: Option<&Value>) -> Result<Self, SendableError> {
        let object = optional_object(value, "runtime.limits")?;
        Ok(Self {
            memory_mb: positive_i64(object, "memory_mb", 2048)?,
            cpu_millis: positive_i64(object, "cpu_millis", 2000)?,
            pids: positive_i64(object, "pids", 256)?,
            tmpfs_mb: positive_i64(object, "tmpfs_mb", 512)?,
            max_output_bytes: positive_i64(object, "max_output_bytes", 1024 * 1024)?
                .try_into()
                .map_err(|_| INVALID_CODE.error("runtime.limits.max_output_bytes is too large"))?,
        })
    }
}

fn positive_i64(object: Option<&Map>, name: &str, default: i64) -> Result<i64, SendableError> {
    let Some(value) = object.and_then(|object| object.get(name)) else {
        return Ok(default);
    };
    value.as_i64().filter(|value| *value > 0).ok_or_else(|| {
        INVALID_CODE.error(format!("runtime.limits.{name} must be a positive integer"))
    })
}
