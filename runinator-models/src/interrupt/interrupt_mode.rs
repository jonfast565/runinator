use super::*;

/// what a handler's `resume` node does to the thread it interrupted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterruptMode {
    /// resume at the same node and let its handler re-read the node run: a terminal action
    /// transitions, a park re-parks, an unstarted node executes.
    #[default]
    Resume,
    /// settle the interrupted node `Succeeded` and take its success edge.
    Continue,
    /// cancel the in-flight node run and re-enter the node fresh, which resets a park's window.
    Restart,
    /// settle the interrupted node `Failed` and take its `on_failure` edge. this does not itself
    /// fail the run — whether the run ends is the main flow's business.
    Fail,
}

impl InterruptMode {
    /// every mode, in the order the UI should offer them: the default first, then the decisions
    /// that move the interrupted thread. the catalog and the `resume` node's field read this, so a
    /// new variant reaches both without a second list to keep in step.
    pub const ALL: [Self; 4] = [Self::Resume, Self::Continue, Self::Restart, Self::Fail];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::Continue => "continue",
            Self::Restart => "restart",
            Self::Fail => "fail",
        }
    }
}

impl std::str::FromStr for InterruptMode {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "resume" => Ok(Self::Resume),
            "continue" => Ok(Self::Continue),
            "restart" => Ok(Self::Restart),
            "fail" => Ok(Self::Fail),
            _ => Err("unknown interrupt mode"),
        }
    }
}

impl std::fmt::Display for InterruptMode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}
