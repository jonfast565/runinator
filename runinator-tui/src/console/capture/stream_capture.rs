use std::fs::File;
use std::io;

use super::{Reader, Screen, platform};

/// Restores process streams before draining their reader, including failed startup.
pub(crate) struct StreamCapture {
    redirect: Option<platform::Redirect>,
    reader: Option<Reader>,
}

impl StreamCapture {
    pub(crate) fn install<T>(
        start_reader: impl FnOnce(File) -> io::Result<(Reader, T)>,
    ) -> io::Result<(Self, Screen, T)> {
        let (redirect, screen, source) = platform::install()?;
        let (reader, sink) = start_reader(source)?;
        Ok((
            Self {
                redirect: Some(redirect),
                reader: Some(reader),
            },
            screen,
            sink,
        ))
    }

    pub(crate) fn restore(&mut self) {
        drop(self.redirect.take());
        if let Some(reader) = self.reader.take() {
            reader.finish();
        }
    }
}

impl Drop for StreamCapture {
    fn drop(&mut self) {
        self.restore();
    }
}
