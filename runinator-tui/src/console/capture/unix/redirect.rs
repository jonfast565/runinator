use super::*;

pub(crate) struct Redirect {
    pub(super) stdout: File,
    pub(super) stderr: File,
}

impl Drop for Redirect {
    fn drop(&mut self) {
        let _ = io::stdout().flush();
        let _ = io::stderr().flush();
        unsafe {
            libc::dup2(self.stdout.as_raw_fd(), libc::STDOUT_FILENO);
            libc::dup2(self.stderr.as_raw_fd(), libc::STDERR_FILENO);
        }
    }
}
