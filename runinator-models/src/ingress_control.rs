//! Durable operator controls for external and broker ingress.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    orchestration::{IngressEvent, IngressTarget, IngressTargetKind},
    rbac::ScopeRef,
    value::Value,
};

pub const INGRESS_CONTROL_QUEUE_CAPACITY: i64 = 100;
/// A browser-owned broker-inspection session must renew before this lease expires. The short
/// timeout makes a disconnected or closed inspector fail safe without leaving traffic captured.
pub const BROKER_INGRESS_SESSION_TTL_SECONDS: i64 = 15;

mod external_ingress_gate_mode;
pub use self::external_ingress_gate_mode::ExternalIngressGateMode;

mod ingress_control_state;
pub use self::ingress_control_state::IngressControlState;

mod external_ingress_capture;
pub use self::external_ingress_capture::ExternalIngressCapture;

mod broker_ingress_session_mode;
pub use self::broker_ingress_session_mode::BrokerIngressSessionMode;

mod broker_ingress_capture;
pub use self::broker_ingress_capture::BrokerIngressCapture;

mod broker_message_direction;
pub use self::broker_message_direction::BrokerMessageDirection;

mod external_ingress_gate;
pub use external_ingress_gate::ExternalIngressGate;

mod external_ingress_record;
pub use external_ingress_record::ExternalIngressRecord;

mod broker_ingress_session;
pub use broker_ingress_session::BrokerIngressSession;

mod broker_ingress_capture_request;
pub use broker_ingress_capture_request::BrokerIngressCaptureRequest;

mod broker_ingress_record;
pub use broker_ingress_record::BrokerIngressRecord;

mod broker_message_record;
pub use broker_message_record::BrokerMessageRecord;

mod ingress_control_query;
pub use ingress_control_query::IngressControlQuery;

mod external_ingress_capture_request;
pub use external_ingress_capture_request::ExternalIngressCaptureRequest;
