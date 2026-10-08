use super::*;

pub(crate) struct Redirect {
    pub(super) stdout: HANDLE,
    pub(super) stderr: HANDLE,
    pub(super) write: Option<File>,
    pub(super) code_page: Option<u32>,
}

// These process-wide kernel handles can be restored from the thread owning the capture.
unsafe impl Send for Redirect {}

impl Drop for Redirect {
    fn drop(&mut self) {
        let _ = io::stdout().flush();
        let _ = io::stderr().flush();
        unsafe {
            SetStdHandle(STD_OUTPUT_HANDLE, self.stdout);
            SetStdHandle(STD_ERROR_HANDLE, self.stderr);
        }
        if let Some(code_page) = self.code_page.take() {
            unsafe { SetConsoleOutputCP(code_page) };
        }
        drop(self.write.take());
    }
}
