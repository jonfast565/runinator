#[derive(Debug, serde::Serialize)]
pub struct LicenseInstallationResponse {
    pub installation_id: uuid::Uuid,
}
