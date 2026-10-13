use super::ForeignLanguageAdapter;

pub(super) static ADA: Ada = Ada;

pub(super) struct Ada;

impl ForeignLanguageAdapter for Ada {
    fn canonical(&self) -> &'static str {
        "ada"
    }

    fn source_filename(&self) -> &'static str {
        "runinator_foreign.adb"
    }

    fn runner_filename(&self) -> &'static str {
        ""
    }

    fn runner_source(&self) -> &'static str {
        ""
    }
}
