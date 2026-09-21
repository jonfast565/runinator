/// where an argument goes on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Form {
    /// a bare value, in declaration order.
    Positional,
    /// `--name`, carrying the long flag.
    Flag(String),
}
