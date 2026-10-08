#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    // exactly one action. the worker checks an action's function against this metadata before
    // executing, so per-export names would be rejected — and no static list could enumerate
    // every export ever published anyway. the export is named by the action's `FunctionBinding`.
    //
    // the shape comes from `runinator-models` because the engine writes the same metadata into
    // the catalog on publish: publishing must not wait for a worker to register the provider.
    runinator_models::functions::functions_provider_metadata()
}
