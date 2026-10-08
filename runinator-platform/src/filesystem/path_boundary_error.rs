use std::{fmt, io};

#[derive(Debug)]
pub enum PathBoundaryError {
    OutsideRoot,
    Io(io::Error),
}

impl From<io::Error> for PathBoundaryError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for PathBoundaryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideRoot => write!(
                formatter,
                "{} - {}",
                crate::errors::FILE_BOUNDARY.code,
                crate::errors::FILE_BOUNDARY.summary
            ),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for PathBoundaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::OutsideRoot => None,
        }
    }
}
