use super::*;

/// which consumer a receive-shaped request would be taking a delivery for, if any.
pub(super) enum StrandedConsumer {
    Effect(String),
    EffectResult(String),
    Control(String),
    Agent(String),
    Wake(String),
    Ingress(String),
    None,
}

impl StrandedConsumer {
    /// pair the consumer with the delivery the broker actually produced, if it produced one.
    pub(super) fn zip_response(self, response: &TcpResponse) -> Option<StrandedDelivery> {
        match (self, response) {
            (Self::Effect(consumer), TcpResponse::EffectDelivery { delivery }) => {
                Some(StrandedDelivery::Effect {
                    consumer,
                    delivery_id: delivery.delivery_id,
                })
            }
            (Self::EffectResult(consumer), TcpResponse::EffectResultDelivery { delivery }) => {
                Some(StrandedDelivery::EffectResult {
                    consumer,
                    delivery_id: delivery.delivery_id,
                })
            }
            (Self::Control(consumer), TcpResponse::ControlDelivery { delivery }) => {
                Some(StrandedDelivery::Control {
                    consumer,
                    delivery_id: delivery.delivery_id,
                })
            }
            (Self::Agent(consumer), TcpResponse::AgentDelivery { delivery }) => {
                Some(StrandedDelivery::Agent {
                    consumer,
                    delivery_id: delivery.delivery_id,
                })
            }
            (Self::Wake(consumer), TcpResponse::WakeDelivery { delivery }) => {
                Some(StrandedDelivery::Wake {
                    consumer,
                    delivery_id: delivery.delivery_id,
                })
            }
            (Self::Ingress(consumer), TcpResponse::IngressDelivery { delivery }) => {
                Some(StrandedDelivery::Ingress {
                    consumer,
                    delivery_id: delivery.delivery_id,
                })
            }
            _ => None,
        }
    }
}
