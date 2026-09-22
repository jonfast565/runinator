use super::*;

#[derive(Debug, Clone)]
pub struct RunSearch {
    pub status: Option<String>,
    pub created_from: i64,
    pub created_to: i64,
    pub descending: bool,
    pub before: Option<(i64, Uuid)>,
    pub limit: i64,
}
