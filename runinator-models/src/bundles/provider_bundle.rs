#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct ProviderBundle {
    #[serde(default)]
    pub providers: Vec<ProviderMetadata>,
}

impl Bundle for ProviderBundle {
    const RESOURCE: &'static str = "/providers/import";
}

impl runinator_platform::validation::Validate for ProviderBundle {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        for (index, provider) in self.providers.iter().enumerate() {
            runinator_platform::validation::Validate::validate(provider).map_err(|error| {
                runinator_platform::validation::ValidationError::new(
                    format!("providers[{index}].{}", error.path),
                    error.message,
                )
            })?;
        }
        runinator_platform::validation::serialized("provider_bundle", self)
    }
}
