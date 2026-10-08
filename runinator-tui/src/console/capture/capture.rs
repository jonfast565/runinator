use super::{Result, Screen, Shared, StreamCapture, spawn_reader};

pub(crate) struct Capture {
    inner: StreamCapture,
}

impl Capture {
    pub(crate) fn install(limit: usize) -> Result<(Self, Screen, Shared)> {
        let (inner, screen, transcript) =
            StreamCapture::install(|source| spawn_reader(source, limit))?;
        Ok((Self { inner }, screen, transcript))
    }

    pub(crate) fn restore(&mut self) {
        self.inner.restore();
    }
}
