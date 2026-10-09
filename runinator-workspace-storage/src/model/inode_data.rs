use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InodeData {
    File(Id),
    Directory(Option<Id>),
    Symlink(String),
}

impl InodeData {
    pub(crate) fn valid_symlink_target(target: &str) -> bool {
        !target.is_empty()
            && target.len() <= MAX_SYMLINK_TARGET_BYTES
            && !target.contains('\0')
            && !target.contains('\\')
    }
}
