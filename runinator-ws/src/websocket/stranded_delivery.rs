use super::*;

/// a delivery this connection took off the broker but may not manage to forward.
///
/// the relay is the only consumer boundary where "received" and "delivered to the worker" are
/// different events: `dispatch` takes a delivery from the broker, and the socket can die before the
/// reply carrying it reaches the agent. without this, that delivery stays leased to a consumer that
/// will never ack it and the work stalls until the lease expires.
pub(super) enum StrandedDelivery {
    Effect { consumer: String, delivery_id: Uuid },
    EffectResult { consumer: String, delivery_id: Uuid },
    Control { consumer: String, delivery_id: Uuid },
    Agent { consumer: String, delivery_id: Uuid },
    Wake { consumer: String, delivery_id: Uuid },
    Ingress { consumer: String, delivery_id: Uuid },
}

impl StrandedDelivery {
    pub(super) fn consumer_for(request: &TcpRequest) -> StrandedConsumer {
        match request {
            TcpRequest::ReceiveEffect { consumer } => StrandedConsumer::Effect(consumer.clone()),
            TcpRequest::ReceiveEffectFor { profile } => {
                StrandedConsumer::Effect(profile.id.clone())
            }
            TcpRequest::ReceiveInfrastructureEffect { consumer } => {
                StrandedConsumer::Effect(consumer.clone())
            }
            TcpRequest::ReceiveEffectResult { consumer } => {
                StrandedConsumer::EffectResult(consumer.clone())
            }
            TcpRequest::ReceiveControlFor { profile } => {
                StrandedConsumer::Control(profile.id.clone())
            }
            TcpRequest::ReceiveControl { consumer } => StrandedConsumer::Control(consumer.clone()),
            TcpRequest::ReceiveAgentFor { profile } => StrandedConsumer::Agent(profile.id.clone()),
            TcpRequest::ReceiveAgent { consumer } => StrandedConsumer::Agent(consumer.clone()),
            TcpRequest::ReceiveWake { consumer } => StrandedConsumer::Wake(consumer.clone()),
            TcpRequest::ReceiveIngress { consumer } => StrandedConsumer::Ingress(consumer.clone()),
            _ => StrandedConsumer::None,
        }
    }

    pub(super) async fn nack(self, broker: &dyn Broker) {
        let (channel, result) = match self {
            Self::Effect {
                consumer,
                delivery_id,
            } => ("effect", broker.nack_effect(&consumer, delivery_id).await),
            Self::EffectResult {
                consumer,
                delivery_id,
            } => (
                "effect_result",
                broker.nack_effect_result(&consumer, delivery_id).await,
            ),
            Self::Control {
                consumer,
                delivery_id,
            } => ("control", broker.nack_control(&consumer, delivery_id).await),
            Self::Agent {
                consumer,
                delivery_id,
            } => ("agent", broker.nack_agent(&consumer, delivery_id).await),
            Self::Wake {
                consumer,
                delivery_id,
            } => ("wake", broker.nack_wake(&consumer, delivery_id).await),
            Self::Ingress {
                consumer,
                delivery_id,
            } => ("ingress", broker.nack_ingress(&consumer, delivery_id).await),
        };
        match result {
            Ok(()) => log::warn!(
                "broker relay: returned an undelivered {channel} delivery after the connection dropped"
            ),
            Err(err) => log::warn!(
                "broker relay: failed to return an undelivered {channel} delivery: {err}"
            ),
        }
    }
}
