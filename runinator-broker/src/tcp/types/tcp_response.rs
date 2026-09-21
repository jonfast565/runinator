use super::*;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TcpResponse {
    Ok,
    ControlDelivery { delivery: ControlDelivery },
    AgentDelivery { delivery: AgentDelivery },
    EffectDelivery { delivery: Box<EffectDelivery> },
    EffectResultDelivery { delivery: EffectResultDelivery },
    WakeDelivery { delivery: WakeDelivery },
    IngressDelivery { delivery: IngressDelivery },
    EventDelivery { delivery: EventDelivery },
    Error { message: String },
}
