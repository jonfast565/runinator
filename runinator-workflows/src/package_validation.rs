//! Type-check pinned exports against their immutable contracts.
use crate::WorkflowValidationError;
use runinator_models::{
    packages::PackageCatalogEntry,
    providers::{ActionMetadata, ParameterMetadata, ProviderMetadata},
    types::RuninatorType,
    workflows::WorkflowDefinition,
};

pub fn validate_workflow_packages(
    workflow: &WorkflowDefinition,
    providers: &[ProviderMetadata],
    packages: &[PackageCatalogEntry],
    config_type: &RuninatorType,
) -> Result<(), WorkflowValidationError> {
    let mut projected = workflow.clone();
    let mut providers = providers.to_vec();
    let mut registered = std::collections::BTreeSet::new();
    for node in &mut projected.definition.nodes {
        for action in node.action.iter_mut().chain(node.compensation.iter_mut()) {
            let Some(binding) = &action.package_binding else {
                continue;
            };
            let entry = packages
                .iter()
                .find(|entry| {
                    entry.export_id == binding.export_id
                        && entry.version_id == binding.version_id
                        && entry.package_id == binding.package_id
                        && entry.artifact_digest == binding.artifact_digest
                })
                .ok_or_else(|| {
                    WorkflowValidationError::TypeError(format!(
                        "node '{}' has an unavailable package binding",
                        node.id
                    ))
                })?;
            let input = action.configuration.get("input").cloned().ok_or_else(|| {
                WorkflowValidationError::TypeError(format!(
                    "node '{}' has no package input",
                    node.id
                ))
            })?;
            let whole_input = input == runinator_models::json!({"$ref":{"params":[]}});
            let name = format!(
                "package_{}{}",
                binding.export_id.simple(),
                if whole_input { "_whole_input" } else { "" }
            );
            if registered.insert(name.clone()) {
                let metadata = entry
                    .action_metadata()
                    .map_err(|error| WorkflowValidationError::TypeError(error.to_string()))?;
                let signature = if whole_input {
                    ActionMetadata::new(&binding.export_name, "frozen whole package input")
                        .with_parameters(vec![ParameterMetadata::required(
                            "input",
                            metadata.parameters_type(),
                        )])
                        .with_results(entry.output.clone())
                } else {
                    metadata
                };
                providers.push(ProviderMetadata {
                    name: name.clone(),
                    actions: vec![signature],
                    metadata: entry
                        .provider
                        .as_ref()
                        .map(|provider| provider.metadata.clone())
                        .unwrap_or_default(),
                });
            }
            action.configuration =
                runinator_models::workflows::WorkflowObject::from_value(if whole_input {
                    runinator_models::json!({"input":input})
                } else {
                    input
                })
                .map_err(WorkflowValidationError::TypeError)?;
            action.provider = name;
            action.function = binding.export_name.clone();
            action.package_binding = None;
        }
    }
    crate::validate_workflow_with_config(&projected, &providers, config_type).map(|_| ())
}

#[cfg(test)]
#[path = "package_validation_tests.rs"]
mod tests;
