use super::ForeignLanguageAdapter;

pub(super) static RUST: Rust = Rust;
pub(super) struct Rust;

impl ForeignLanguageAdapter for Rust {
    fn canonical(&self) -> &'static str {
        "rust"
    }
    fn source_filename(&self) -> &'static str {
        "foreign.rs"
    }
    fn runner_filename(&self) -> &'static str {
        ""
    }
    fn runner_source(&self) -> &'static str {
        ""
    }
}
