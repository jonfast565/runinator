use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InodeData {
    File(Id),
    Directory(Option<Id>),
    Symlink(String),
}
