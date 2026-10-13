use super::ForeignLanguageAdapter;

pub(super) static C_LANGUAGE: C = C;

pub(super) struct C;

impl ForeignLanguageAdapter for C {
    fn canonical(&self) -> &'static str {
        "c"
    }

    fn source_filename(&self) -> &'static str {
        "foreign.c"
    }

    fn runner_filename(&self) -> &'static str {
        ""
    }

    fn runner_source(&self) -> &'static str {
        ""
    }
}
