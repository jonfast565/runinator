// runinator-rexrap-ide: the editor surface over the rexrap language core. completion and hover answer
// "what can go here" and "what is this" for a cursor in a source buffer — author-time assistance,
// not language semantics. they read a document through `runinator-rexrap`'s parser, ast, and
// `analysis` seam, and never influence what a compiled workflow means.
//
// this lives apart from `runinator-rexrap` so the language core stays the thing every service links:
// The WS handlers, the LSP, and the Tauri client use this crate for the two editor endpoints,
// while ctl, the worker, and the compiler path depend only on the core.

mod completion;
mod cursor;
mod documentation;
mod hover;

#[cfg(test)]
mod lib_tests;

pub use completion::{
    RexRapCompletionItem, RexRapCompletionRequest, RexRapCompletionResponse, complete_source,
};
pub use hover::{RexRapHoverRequest, RexRapHoverResponse, hover_source};

fn validate_ide_payload(
    source: &str,
    cursor_byte: usize,
    providers: &[runinator_models::providers::ProviderMetadata],
    payload: &impl serde::Serialize,
) -> Result<(), runinator_platform::validation::ValidationError> {
    use runinator_platform::validation::ValidationError;
    use runinator_platform::validation::bounded_text;
    use runinator_platform::validation::serialized;

    bounded_text("source", source, 2 * 1024 * 1024)?;
    if cursor_byte > source.len() || !source.is_char_boundary(cursor_byte) {
        return Err(ValidationError::new(
            "cursor_byte",
            "must identify a UTF-8 character boundary within source",
        ));
    }
    for (index, provider) in providers.iter().enumerate() {
        validate_ide_provider(provider).map_err(|error| {
            ValidationError::new(format!("providers[{index}].{}", error.path), error.message)
        })?;
    }
    serialized("ide_request", payload)
}

fn validate_ide_provider(
    provider: &runinator_models::providers::ProviderMetadata,
) -> Result<(), runinator_platform::validation::ValidationError> {
    use runinator_platform::validation::{Validate, ValidationError};

    let Some((name, revision)) = provider.name.rsplit_once('@') else {
        return provider.validate();
    };
    let selects_revision = revision == runinator_models::artifacts::RevisionSelector::LATEST
        || revision.parse::<i64>().is_ok_and(|revision| revision > 0);
    if name
        .strip_prefix(runinator_models::packages::PACKAGES_NAMESPACE_PREFIX)
        .is_none_or(str::is_empty)
        || !selects_revision
    {
        return Err(ValidationError::new(
            "name",
            "version contracts require a canonical package name and a positive revision or `latest`",
        ));
    }
    let mut contract = provider.clone();
    contract.name = name.to_owned();
    contract.validate()
}

impl runinator_platform::validation::Validate for RexRapCompletionRequest {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        validate_ide_payload(&self.source, self.cursor_byte, &self.providers, self)
    }
}

impl runinator_platform::validation::Validate for RexRapHoverRequest {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        validate_ide_payload(&self.source, self.cursor_byte, &self.providers, self)
    }
}
