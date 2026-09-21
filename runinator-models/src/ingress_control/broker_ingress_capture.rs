use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "outcome", content = "record", rename_all = "snake_case")]
pub enum BrokerIngressCapture {
    Observed(BrokerIngressRecord),
    Held(BrokerIngressRecord),
    Duplicate(BrokerIngressRecord),
    Full,
}
