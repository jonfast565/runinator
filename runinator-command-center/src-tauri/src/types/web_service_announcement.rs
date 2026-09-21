#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebServiceAnnouncement {
    pub service_id: String,
    pub address: String,
    pub port: u16,
    pub base_path: String,
    pub scheme: String,
    pub relay_path: String,
    pub cluster_id: Uuid,
    pub enrollment_enabled: bool,
    pub spki_pin: Option<String>,
    pub version: String,
    pub last_heartbeat: DateTime<Utc>,
}
