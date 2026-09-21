#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebServiceAnnouncement {
    pub service_id: Uuid,
    pub address: String,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_path: Option<String>,
    pub scheme: String,
    pub relay_path: String,
    pub cluster_id: Uuid,
    pub enrollment_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spki_pin: Option<String>,
    pub version: String,
    pub last_heartbeat: DateTime<Utc>,
}
