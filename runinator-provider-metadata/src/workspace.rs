#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "workspace".into(),
        metadata: Default::default(),
        actions: vec![
            ActionMetadata::new(
                "checkpoint",
                "save the attached workspace and structured result",
            )
            .with_parameters(vec![ParameterMetadata::optional(
                "value",
                RuninatorType::Any,
            )]),
        ],
    }
}
