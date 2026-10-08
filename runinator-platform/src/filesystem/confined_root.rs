use super::PathBoundaryError;
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

/// A canonical root for validating relative native filesystem paths.
pub struct ConfinedRoot {
    path: PathBuf,
}

impl ConfinedRoot {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, PathBoundaryError> {
        Ok(Self {
            path: fs::canonicalize(root)?,
        })
    }

    pub fn resolve_existing(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<PathBuf, PathBoundaryError> {
        let candidate = self.safe_join(relative.as_ref())?;
        let resolved = fs::canonicalize(candidate)?;
        self.ensure_within(&resolved)?;
        Ok(resolved)
    }

    pub fn resolve_optional(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<Option<PathBuf>, PathBoundaryError> {
        let candidate = self.safe_join(relative.as_ref())?;
        match fs::canonicalize(&candidate) {
            Ok(resolved) => {
                self.ensure_within(&resolved)?;
                Ok(Some(resolved))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.validate_existing_ancestor(&candidate)?;
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Validate existing targets and the nearest existing ancestor before creating any parents.
    pub fn resolve_for_write(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<PathBuf, PathBoundaryError> {
        let relative = relative.as_ref();
        let candidate = self.safe_join(relative)?;
        match fs::symlink_metadata(&candidate) {
            Ok(_) => return self.resolve_existing(relative),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let parent = candidate.parent().ok_or(PathBoundaryError::OutsideRoot)?;
        self.validate_existing_ancestor(parent)?;
        fs::create_dir_all(parent)?;
        let parent = fs::canonicalize(parent)?;
        self.ensure_within(&parent)?;
        let name = candidate
            .file_name()
            .ok_or(PathBoundaryError::OutsideRoot)?;
        Ok(parent.join(name))
    }

    fn safe_join(&self, relative: &Path) -> Result<PathBuf, PathBoundaryError> {
        if relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return Err(PathBoundaryError::OutsideRoot);
        }
        Ok(self.path.join(relative))
    }

    fn ensure_within(&self, path: &Path) -> Result<(), PathBoundaryError> {
        if !path.starts_with(&self.path) {
            return Err(PathBoundaryError::OutsideRoot);
        }
        Ok(())
    }

    fn validate_existing_ancestor(&self, path: &Path) -> Result<(), PathBoundaryError> {
        let mut ancestor = path;
        loop {
            match fs::symlink_metadata(ancestor) {
                Ok(_) => return self.ensure_within(&fs::canonicalize(ancestor)?),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    ancestor = ancestor.parent().ok_or(PathBoundaryError::OutsideRoot)?;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
}

#[cfg(test)]
#[path = "confined_root_tests.rs"]
mod tests;
