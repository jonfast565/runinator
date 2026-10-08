use std::io::{self, Write};

#[derive(Default)]
pub(super) struct WriteProbe {
    pub(super) bytes: Vec<u8>,
    pub(super) flushes: usize,
    pub(super) fail_payload: bool,
    pub(super) fail_separator: bool,
    pub(super) fail_flush: bool,
}

impl Write for WriteProbe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes == b"\n" && self.fail_separator {
            return Err(io::Error::other("separator refused"));
        }
        if bytes != b"\n" && self.fail_payload {
            return Err(io::Error::other("payload refused"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fail_flush {
            return Err(io::Error::other("flush refused"));
        }
        self.flushes += 1;
        Ok(())
    }
}
