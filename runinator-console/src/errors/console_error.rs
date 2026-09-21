/// what went wrong preparing a cell.
#[derive(Debug)]
pub enum ConsoleError {
    /// the cell did not parse as any fragment or program.
    Unparseable(String),
    /// the cell parsed but could not be compiled into something runnable.
    Uncompilable(String),
    /// the cell is empty or only comments.
    Empty,
}

impl std::fmt::Display for ConsoleError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unparseable(detail) => {
                write!(formatter, "CONSOLE001 - cell does not parse: {detail}")
            }
            Self::Uncompilable(detail) => {
                write!(formatter, "CONSOLE002 - cell cannot be compiled: {detail}")
            }
            Self::Empty => write!(formatter, "CONSOLE003 - cell is empty: nothing to run"),
        }
    }
}

impl std::error::Error for ConsoleError {}
