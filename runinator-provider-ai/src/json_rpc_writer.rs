use runinator_models::{json, value::Value};
use runinator_platform::errors::{ErrorDescriptor, SendableError};
use std::io::Write;

pub(crate) struct JsonRpcWriter<'a, W> {
    output: &'a mut W,
    error: ErrorDescriptor,
    write_context: Option<&'static str>,
}

impl<'a, W: Write> JsonRpcWriter<'a, W> {
    pub(crate) fn new(
        output: &'a mut W,
        error: ErrorDescriptor,
        write_context: Option<&'static str>,
    ) -> Self {
        Self {
            output,
            error,
            write_context,
        }
    }

    pub(crate) fn request(
        &mut self,
        id: i64,
        method: &str,
        params: Value,
    ) -> Result<(), SendableError> {
        self.value(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
    }

    pub(crate) fn notification(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<(), SendableError> {
        self.value(json!({ "jsonrpc": "2.0", "method": method, "params": params }))
    }

    pub(crate) fn value(&mut self, value: Value) -> Result<(), SendableError> {
        serde_json::to_writer(&mut *self.output, &value)
            .map_err(|error| self.error.error(error))?;
        self.output
            .write_all(b"\n")
            .and_then(|()| self.output.flush())
            .map_err(|error| match self.write_context {
                Some(context) => self.error.error(format!("{context}: {error}")),
                None => self.error.error(error),
            })
    }
}

#[cfg(test)]
#[path = "json_rpc_writer_tests.rs"]
mod tests;
