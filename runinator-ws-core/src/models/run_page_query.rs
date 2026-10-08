use super::*;
use runinator_models::runs::{RunPage, RunSearch};

#[derive(Debug, Default, Deserialize)]
pub struct RunPageQuery {
    pub status: Option<String>,
    #[serde(rename = "from")]
    pub created_from: Option<i64>,
    #[serde(rename = "to")]
    pub created_to: Option<i64>,
    pub order: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
}

impl RunPageQuery {
    pub fn search<T>(&self) -> Result<RunSearch, String> {
        let status = self
            .status
            .as_deref()
            .map(WorkflowStatus::try_from)
            .transpose()?
            .map(|status| status.as_str().to_string());
        let descending = match self.order.as_deref().unwrap_or("desc") {
            "desc" => true,
            "asc" => false,
            _ => return Err("order must be asc or desc".into()),
        };
        let from = self.created_from.unwrap_or(i64::MIN);
        let to = self.created_to.unwrap_or(i64::MAX);
        if from > to {
            return Err("from must be at or before to".into());
        }
        let before = match self.cursor.as_deref() {
            Some(cursor) => Some(RunPage::<T>::parse_cursor(cursor).ok_or("invalid run cursor")?),
            None => None,
        };
        Ok(RunSearch {
            status,
            created_from: from,
            created_to: to,
            descending,
            before,
            limit: self.limit.unwrap_or(50).clamp(1, 100) as i64 + 1,
        })
    }
}

#[cfg(test)]
#[path = "run_page_query_tests.rs"]
mod tests;
