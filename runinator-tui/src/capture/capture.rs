use super::*;

pub(crate) struct Capture {
    inner: StreamCapture,
}

impl Capture {
    pub(crate) fn install(dashboard: Arc<Dashboard>) -> io::Result<(Self, Screen)> {
        let (inner, screen, ()) = StreamCapture::install(|source| {
            spawn_reader(source, dashboard).map(|reader| (reader, ()))
        })?;
        Ok((Self { inner }, screen))
    }

    pub(crate) fn restore(&mut self) {
        self.inner.restore();
    }
}
