use crate::errors::{self, ErrorDescriptor};
use std::{error::Error, fmt, io};
#[derive(Debug)]
pub enum FileError {
    Io(io::Error),
    ParentMissing,
    ReadLimitBefore,
    ReadLimitDuring,
    Truncated,
    OffsetOverflow,
}
impl FileError {
    pub fn descriptor(&self) -> ErrorDescriptor {
        match self {
            Self::Io(_) => errors::FILE_IO,
            Self::ParentMissing => errors::FILE_PARENT,
            Self::ReadLimitBefore | Self::ReadLimitDuring => errors::FILE_LIMIT,
            Self::Truncated => errors::FILE_TRUNCATED,
            Self::OffsetOverflow => errors::FILE_OFFSET,
        }
    }
}
impl From<io::Error> for FileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let descriptor = self.descriptor();
        write!(f, "{} - {}", descriptor.code, descriptor.summary)?;
        if let Self::Io(error) = self {
            write!(f, ": {error}")?;
        }
        Ok(())
    }
}
impl Error for FileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        if let Self::Io(error) = self {
            Some(error)
        } else {
            None
        }
    }
}
