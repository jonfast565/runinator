/// The artifact family opened by a typed import. An absent kind is reserved for `std` imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Workflow,
    Functions,
    Settings,
    Module,
}

impl ImportKind {
    pub const fn keyword(self) -> &'static str {
        match self {
            Self::Workflow => "workflow",
            Self::Functions => "functions",
            Self::Settings => "settings",
            Self::Module => "module",
        }
    }
}
