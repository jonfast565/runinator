use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrokerIngressSessionMode {
    #[default]
    Off,
    Observe,
    HoldOrchestrationNudges,
}

impl BrokerIngressSessionMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Observe => "observe",
            Self::HoldOrchestrationNudges => "hold_orchestration_nudges",
        }
    }
}
