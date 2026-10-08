//! Browser bindings for the portable `runinatorctl` command language.

mod request;

use request::Request;
use serde_json::json;
use wasm_bindgen::prelude::*;

/// Execute one small command-language operation through a stable JSON boundary. Keeping the ABI
/// here means TypeScript never needs to understand clap internals and adding an operation does not
/// multiply generated binding types.
#[wasm_bindgen]
pub fn invoke(request: &str) -> String {
    let response = serde_json::from_str::<Request>(request)
        .map_err(|error| error.to_string())
        .and_then(Request::dispatch);
    match response {
        Ok(value) => json!({ "ok": true, "value": value }).to_string(),
        Err(error) => json!({ "ok": false, "error": error }).to_string(),
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
