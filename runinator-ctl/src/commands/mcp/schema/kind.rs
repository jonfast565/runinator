/// what an argument accepts, which is what decides both its json type and how it is written back
/// out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// a flag that is present or absent.
    Boolean,
    /// one value.
    Text,
    /// a repeatable value.
    List,
}
