//! json helpers shared across the http surface.

use runinator_models::value::Value;

/// deep-merge `overlay` into `target`: objects merge key by key, anything else replaces.
pub fn merge_json(target: &mut Value, overlay: Value) {
    target.merge_overlay(overlay);
}
