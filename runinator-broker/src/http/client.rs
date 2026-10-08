use crate::{
    http::types::{
        AckRequest, PublishAgentRequest, PublishControlRequest, PublishEffectRequest,
        PublishEffectResultRequest, PublishEventRequest, PublishIngressRequest, PublishWakeRequest,
        ReceiveAgentResponse, ReceiveControlResponse, ReceiveEffectResponse,
        ReceiveEffectResultResponse, ReceiveEventResponse, ReceiveIngressResponse, ReceiveRequest,
        ReceiveWakeResponse,
    },
    AgentCommand, AgentDelivery, Broker, BrokerError, ConsumerProfile, ControlCommand,
    ControlDelivery, EffectDelivery, EffectMessage, EffectResultDelivery, EffectResultMessage,
    EventDelivery, EventMessage, IngressDelivery, IngressMessage, WakeDelivery, WakeMessage,
};
use async_trait::async_trait;
use reqwest::{Client, Response, StatusCode, Url};
use serde::de::DeserializeOwned;
use uuid::Uuid;

#[derive(Clone)]
pub struct HttpBroker {
    client: Client,
    base_url: Url,
}

impl HttpBroker {
    pub fn new(base_url: Url, client: Client) -> Self {
        Self { client, base_url }
    }

    fn endpoint(&self, path: &str) -> Result<Url, BrokerError> {
        self.base_url
            .join(path)
            .map_err(|err| BrokerError::Internal(err.to_string()))
    }

    async fn post_ack(
        &self,
        path: &str,
        consumer: &str,
        delivery_id: Uuid,
    ) -> Result<(), BrokerError> {
        let url = self.endpoint(path)?;
        let response =
            runinator_platform::http::send_async_builder(self.client.post(url).json(&AckRequest {
                consumer: consumer.to_string(),
                delivery_id,
            }))
            .await
            .map_err(|err| BrokerError::Internal(err.to_string()))?;
        match response.status() {
            StatusCode::OK => Ok(()),
            status => Err(BrokerError::Internal(format!(
                "unexpected {path} status: {status}"
            ))),
        }
    }

    async fn receive_agent_request(
        &self,
        request: ReceiveRequest,
    ) -> Result<AgentDelivery, BrokerError> {
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(self.endpoint("agent/receive")?)
                .json(&request),
        )
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;
        decode_receive::<ReceiveAgentResponse>(response, "agent receive")
            .await
            .map(|payload| payload.delivery)
    }

    async fn receive_effect_request(
        &self,
        path: &str,
        consumer: &str,
        profile: Option<ConsumerProfile>,
    ) -> Result<EffectDelivery, BrokerError> {
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(self.endpoint(path)?)
                .json(&ReceiveRequest {
                    consumer: consumer.to_string(),
                    profile,
                }),
        )
        .await
        .map_err(|error| BrokerError::Internal(error.to_string()))?;
        decode_receive::<ReceiveEffectResponse>(response, "effect receive")
            .await
            .map(|payload| payload.delivery)
    }
}

#[async_trait]
impl Broker for HttpBroker {
    fn supports_workflow_effect_channels(&self) -> bool {
        true
    }

    fn supports_agent_channel(&self) -> bool {
        true
    }

    async fn heartbeat(&self) -> Result<(), BrokerError> {
        let response =
            runinator_platform::http::send_async_builder(self.client.get(self.endpoint("health")?))
                .await
                .map_err(|err| BrokerError::Internal(err.to_string()))?;
        match response.status() {
            StatusCode::OK => Ok(()),
            status => Err(BrokerError::Internal(format!(
                "unexpected broker health status: {status}"
            ))),
        }
    }

    async fn publish_control(&self, command: ControlCommand) -> Result<(), BrokerError> {
        let url = self.endpoint("control/publish")?;
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(url)
                .json(&PublishControlRequest { command }),
        )
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        publish_status(response.status(), "control publish", None)
    }

    async fn receive_control(&self, consumer: &str) -> Result<ControlDelivery, BrokerError> {
        let url = self.endpoint("control/receive")?;
        let response = runinator_platform::http::send_async_builder(self.client.post(url).json(
            &ReceiveRequest {
                consumer: consumer.to_string(),
                profile: None,
            },
        ))
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        decode_receive::<ReceiveControlResponse>(response, "control receive")
            .await
            .map(|payload| payload.delivery)
    }

    async fn receive_control_for(
        &self,
        profile: &ConsumerProfile,
    ) -> Result<ControlDelivery, BrokerError> {
        let url = self.endpoint("control/receive")?;
        let response = runinator_platform::http::send_async_builder(self.client.post(url).json(
            &ReceiveRequest {
                consumer: profile.id.clone(),
                profile: Some(profile.clone()),
            },
        ))
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        decode_receive::<ReceiveControlResponse>(response, "control receive")
            .await
            .map(|payload| payload.delivery)
    }

    async fn ack_control(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("control/ack", consumer, delivery_id).await
    }

    async fn nack_control(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("control/nack", consumer, delivery_id).await
    }

    async fn publish_agent(&self, command: AgentCommand) -> Result<(), BrokerError> {
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(self.endpoint("agent/publish")?)
                .json(&PublishAgentRequest { command }),
        )
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;
        publish_status(response.status(), "agent publish", None)
    }

    async fn receive_agent(&self, consumer: &str) -> Result<AgentDelivery, BrokerError> {
        self.receive_agent_request(ReceiveRequest {
            consumer: consumer.to_string(),
            profile: None,
        })
        .await
    }

    async fn receive_agent_for(
        &self,
        profile: &ConsumerProfile,
    ) -> Result<AgentDelivery, BrokerError> {
        self.receive_agent_request(ReceiveRequest {
            consumer: profile.id.clone(),
            profile: Some(profile.clone()),
        })
        .await
    }

    async fn ack_agent(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("agent/ack", consumer, delivery_id).await
    }

    async fn nack_agent(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("agent/nack", consumer, delivery_id).await
    }

    async fn publish_effect(&self, message: EffectMessage) -> Result<(), BrokerError> {
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(self.endpoint("effects/publish")?)
                .json(&PublishEffectRequest { message }),
        )
        .await
        .map_err(|error| BrokerError::Internal(error.to_string()))?;
        publish_status(response.status(), "effect publish", None)
    }

    async fn receive_effect(&self, consumer: &str) -> Result<EffectDelivery, BrokerError> {
        self.receive_effect_request("effects/receive", consumer, None)
            .await
    }

    async fn receive_effect_for(
        &self,
        profile: &ConsumerProfile,
    ) -> Result<EffectDelivery, BrokerError> {
        self.receive_effect_request("effects/receive", &profile.id, Some(profile.clone()))
            .await
    }

    async fn receive_infrastructure_effect(
        &self,
        consumer: &str,
    ) -> Result<EffectDelivery, BrokerError> {
        self.receive_effect_request("effects/infrastructure/receive", consumer, None)
            .await
    }

    async fn ack_effect(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("effects/ack", consumer, delivery_id).await
    }

    async fn nack_effect(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("effects/nack", consumer, delivery_id).await
    }

    async fn publish_effect_result(&self, message: EffectResultMessage) -> Result<(), BrokerError> {
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(self.endpoint("effect-results/publish")?)
                .json(&PublishEffectResultRequest { message }),
        )
        .await
        .map_err(|error| BrokerError::Internal(error.to_string()))?;
        publish_status(response.status(), "effect-result publish", None)
    }

    async fn receive_effect_result(
        &self,
        consumer: &str,
    ) -> Result<EffectResultDelivery, BrokerError> {
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(self.endpoint("effect-results/receive")?)
                .json(&ReceiveRequest {
                    consumer: consumer.to_string(),
                    profile: None,
                }),
        )
        .await
        .map_err(|error| BrokerError::Internal(error.to_string()))?;
        decode_receive::<ReceiveEffectResultResponse>(response, "effect-result receive")
            .await
            .map(|payload| payload.delivery)
    }

    async fn ack_effect_result(
        &self,
        consumer: &str,
        delivery_id: Uuid,
    ) -> Result<(), BrokerError> {
        self.post_ack("effect-results/ack", consumer, delivery_id)
            .await
    }

    async fn nack_effect_result(
        &self,
        consumer: &str,
        delivery_id: Uuid,
    ) -> Result<(), BrokerError> {
        self.post_ack("effect-results/nack", consumer, delivery_id)
            .await
    }

    async fn publish_wake(&self, message: WakeMessage) -> Result<(), BrokerError> {
        let url = self.endpoint("wake/publish")?;
        let dedupe_key = message.dedupe_key_or_hash();
        let response = runinator_platform::http::send_async_builder(
            self.client.post(url).json(&PublishWakeRequest { message }),
        )
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        publish_status(response.status(), "wake publish", Some(dedupe_key))
    }

    async fn receive_wake(&self, consumer: &str) -> Result<WakeDelivery, BrokerError> {
        let url = self.endpoint("wake/receive")?;
        let response = runinator_platform::http::send_async_builder(self.client.post(url).json(
            &ReceiveRequest {
                consumer: consumer.to_string(),
                profile: None,
            },
        ))
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        decode_receive::<ReceiveWakeResponse>(response, "wake receive")
            .await
            .map(|payload| payload.delivery)
    }

    async fn ack_wake(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("wake/ack", consumer, delivery_id).await
    }

    async fn nack_wake(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("wake/nack", consumer, delivery_id).await
    }

    async fn publish_ingress(&self, message: IngressMessage) -> Result<(), BrokerError> {
        let url = self.endpoint("ingress/publish")?;
        let dedupe_key = message.dedupe_key_or_hash();
        let response = runinator_platform::http::send_async_builder(
            self.client
                .post(url)
                .json(&PublishIngressRequest { message }),
        )
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        publish_status(response.status(), "ingress publish", Some(dedupe_key))
    }

    async fn receive_ingress(&self, consumer: &str) -> Result<IngressDelivery, BrokerError> {
        let url = self.endpoint("ingress/receive")?;
        let response = runinator_platform::http::send_async_builder(self.client.post(url).json(
            &ReceiveRequest {
                consumer: consumer.to_string(),
                profile: None,
            },
        ))
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        decode_receive::<ReceiveIngressResponse>(response, "ingress receive")
            .await
            .map(|payload| payload.delivery)
    }

    async fn ack_ingress(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("ingress/ack", consumer, delivery_id).await
    }

    async fn nack_ingress(&self, consumer: &str, delivery_id: Uuid) -> Result<(), BrokerError> {
        self.post_ack("ingress/nack", consumer, delivery_id).await
    }

    async fn publish_event(&self, message: EventMessage) -> Result<(), BrokerError> {
        let url = self.endpoint("events/publish")?;
        let response = runinator_platform::http::send_async_builder(
            self.client.post(url).json(&PublishEventRequest { message }),
        )
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        publish_status(response.status(), "event publish", None)
    }

    async fn receive_event(&self, consumer: &str) -> Result<EventDelivery, BrokerError> {
        let url = self.endpoint("events/receive")?;
        let response = runinator_platform::http::send_async_builder(self.client.post(url).json(
            &ReceiveRequest {
                consumer: consumer.to_string(),
                profile: None,
            },
        ))
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))?;

        decode_receive::<ReceiveEventResponse>(response, "event receive")
            .await
            .map(|payload| payload.delivery)
    }
}

async fn decode_receive<T>(response: Response, operation: &str) -> Result<T, BrokerError>
where
    T: DeserializeOwned,
{
    let status = response.status();
    if status != StatusCode::OK {
        return Err(BrokerError::Internal(format!(
            "unexpected {operation} status: {status}"
        )));
    }
    response
        .json()
        .await
        .map_err(|err| BrokerError::Internal(err.to_string()))
}

fn publish_status(
    status: StatusCode,
    operation: &str,
    dedupe_key: Option<String>,
) -> Result<(), BrokerError> {
    if matches!(status, StatusCode::OK | StatusCode::CREATED) {
        return Ok(());
    }
    if status == StatusCode::CONFLICT {
        if let Some(key) = dedupe_key {
            return Err(BrokerError::Duplicate(key));
        }
    }
    Err(BrokerError::Internal(format!(
        "unexpected {operation} status: {status}"
    )))
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
