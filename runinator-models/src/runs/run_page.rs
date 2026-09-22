use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunPage<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

impl<T> RunPage<T> {
    pub fn from_rows(mut items: Vec<T>, limit: usize, cursor: impl Fn(&T) -> String) -> Self {
        let next_cursor = if items.len() > limit {
            items.truncate(limit);
            items.last().map(cursor)
        } else {
            None
        };
        Self { items, next_cursor }
    }

    pub fn parse_cursor(value: &str) -> Option<(i64, Uuid)> {
        let (time, id) = value.split_once(':')?;
        Some((time.parse().ok()?, id.parse().ok()?))
    }
}
