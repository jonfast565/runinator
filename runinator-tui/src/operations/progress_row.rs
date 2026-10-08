#[derive(Clone)]
pub(super) struct ProgressRow {
    pub(super) effect_id: Option<uuid::Uuid>,
    pub(super) member_run_id: Option<uuid::Uuid>,
    pub(super) name: String,
    pub(super) status: String,
    pub(super) links: String,
    pub(super) visits: usize,
    pub(super) attempt: Option<u32>,
    pub(super) error: Option<String>,
    pub(super) created_ms: Option<i64>,
    pub(super) active_ms: Option<i64>,
    pub(super) finished_ms: Option<i64>,
    pub(super) timed: bool,
}

impl ProgressRow {
    pub(super) fn topology(name: String, status: &str, links: String) -> Self {
        Self {
            effect_id: None,
            member_run_id: None,
            name,
            status: status.into(),
            links,
            visits: 0,
            attempt: None,
            error: None,
            created_ms: None,
            active_ms: None,
            finished_ms: None,
            timed: false,
        }
    }

    pub(super) fn detail(&self, now_ms: i64) -> String {
        if self.status == "pending" {
            return format!("{} · pending · not reached", self.name);
        }
        let timing = match (self.created_ms, self.finished_ms) {
            (Some(start), Some(end)) => format!("{} ms", end.saturating_sub(start)),
            (Some(start), None) if self.timed => {
                format!("{} ms elapsed", now_ms.saturating_sub(start))
            }
            _ => "untimed tick".into(),
        };
        format!(
            "{} · {} · {} · visits {} · attempt {}{}",
            self.name,
            self.status,
            timing,
            self.visits,
            self.attempt
                .map_or_else(|| "—".into(), |value| value.to_string()),
            self.error
                .as_ref()
                .map(|error| format!(" · error: {error}"))
                .unwrap_or_default()
        )
    }
}
