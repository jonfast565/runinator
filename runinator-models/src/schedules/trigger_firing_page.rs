use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerFiringPage {
    pub items: Vec<TriggerFiringRecord>,
    pub next_cursor: Option<String>,
}

impl TriggerFiringPage {
    pub fn from_rows(mut items: Vec<TriggerFiringRecord>, limit: usize) -> Self {
        let next_cursor = if items.len() > limit {
            items.truncate(limit);
            items
                .last()
                .map(|item| format!("{}:{}", item.created_at.timestamp(), item.id))
        } else {
            None
        };
        Self { items, next_cursor }
    }

    pub fn parse_cursor(cursor: &str) -> Option<(i64, Uuid)> {
        let (time, id) = cursor.split_once(':')?;
        Some((time.parse().ok()?, id.parse().ok()?))
    }
}
