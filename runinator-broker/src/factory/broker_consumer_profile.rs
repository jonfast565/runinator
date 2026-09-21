/// The channels a caller needs from a broker connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokerConsumerProfile {
    /// A workflow runtime publishes effect commands and consumes their results.
    WorkflowRuntime,
    /// The timer relay only needs the wake and ingress channels.
    Waker,
    /// A broker-only service that announces lifecycle observations on ingress but consumes no
    /// workflow channel (the archiver today).
    IngressPublisher,
    /// A provider worker consumes effects/control and publishes effect results.
    Worker,
}

impl BrokerConsumerProfile {
    pub(super) fn needs_workflow_effect_channels(self) -> bool {
        matches!(self, Self::WorkflowRuntime | Self::Worker)
    }
}
