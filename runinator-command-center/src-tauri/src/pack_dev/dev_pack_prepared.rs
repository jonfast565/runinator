use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct DevPackPrepared {
    pub path: String,
    pub files: Vec<DevPackFile>,
    pub bytes: Vec<u8>,
}
