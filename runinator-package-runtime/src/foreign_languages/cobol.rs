use super::ForeignLanguageAdapter;

pub(super) static COBOL: Cobol = Cobol;

pub(super) struct Cobol;

impl ForeignLanguageAdapter for Cobol {
    fn canonical(&self) -> &'static str {
        "cobol"
    }

    fn source_filename(&self) -> &'static str {
        "foreign.cob"
    }

    fn runner_filename(&self) -> &'static str {
        ""
    }

    fn runner_source(&self) -> &'static str {
        ""
    }
}
