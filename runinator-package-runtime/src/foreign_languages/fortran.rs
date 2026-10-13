use super::ForeignLanguageAdapter;

pub(super) static FORTRAN: Fortran = Fortran;

pub(super) struct Fortran;

impl ForeignLanguageAdapter for Fortran {
    fn canonical(&self) -> &'static str {
        "fortran"
    }

    fn source_filename(&self) -> &'static str {
        "foreign.f90"
    }

    fn runner_filename(&self) -> &'static str {
        ""
    }

    fn runner_source(&self) -> &'static str {
        ""
    }
}
