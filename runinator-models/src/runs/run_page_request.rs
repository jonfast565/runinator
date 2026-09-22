#[derive(Debug, Clone, Default)]
pub struct RunPageRequest {
    pub status: Option<String>,
    pub created_from: Option<i64>,
    pub created_to: Option<i64>,
    pub descending: bool,
    pub cursor: Option<String>,
    pub limit: usize,
}
