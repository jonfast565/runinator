use std::{fs, path::Path, path::PathBuf};

use runinator_platform::errors::SendableError;
use uuid::Uuid;

use crate::errors::PACKAGE_UNREADABLE;

/// invocation staging removed on every exit path, including cancellation and invalid output.
pub(super) struct InvocationDirectory(PathBuf);

impl InvocationDirectory {
    pub(super) fn create(package_path: &Path) -> Result<Self, SendableError> {
        let base = package_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        let directory = base.join(format!("invocation-{}", Uuid::new_v4().simple()));
        fs::create_dir(&directory).map_err(|err| {
            PACKAGE_UNREADABLE.error(format!("failed to create invocation directory: {err}"))
        })?;
        let guard = Self(directory);
        // the sandbox uid may traverse the private directory but must not list or add files.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(guard.path(), fs::Permissions::from_mode(0o711)).map_err(
                |err| {
                    PACKAGE_UNREADABLE
                        .error(format!("failed to prepare invocation directory: {err}"))
                },
            )?;
        }
        Ok(guard)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl std::ops::Deref for InvocationDirectory {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.path()
    }
}

impl AsRef<Path> for InvocationDirectory {
    fn as_ref(&self) -> &Path {
        self.path()
    }
}

impl Drop for InvocationDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.path());
    }
}
