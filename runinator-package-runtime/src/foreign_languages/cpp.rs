use super::ForeignLanguageAdapter;

pub(super) static CPP: Cpp = Cpp;

pub(super) struct Cpp;

impl ForeignLanguageAdapter for Cpp {
    fn canonical(&self) -> &'static str {
        "cpp"
    }

    fn source_filename(&self) -> &'static str {
        "foreign.cpp"
    }

    fn runner_filename(&self) -> &'static str {
        ""
    }

    fn runner_source(&self) -> &'static str {
        ""
    }
}
