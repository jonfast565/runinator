/// the authored delimiter form of a string literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringStyle {
    Quoted,
    Multiline,
    Verbatim,
    VerbatimMultiline,
}

impl StringStyle {
    pub fn is_verbatim(self) -> bool {
        matches!(self, Self::Verbatim | Self::VerbatimMultiline)
    }

    pub fn is_multiline(self) -> bool {
        matches!(self, Self::Multiline | Self::VerbatimMultiline)
    }
}
