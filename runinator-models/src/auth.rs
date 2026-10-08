// Authentication and identity wire types. Credentials carry identity only; authorization is
// resolved from live RBAC state.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::rbac::{Action, PlatformRole, RoleAssignment, SystemRole};
use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::http_url;
use runinator_platform::validation::identifier;
use runinator_platform::validation::optional_email;
use runinator_platform::validation::optional_text;
use runinator_platform::validation::required_text;
use runinator_platform::validation::string_map;

/// the local-password identity provider tag. future SSO providers use `"OpenID Connect (OIDC):<issuer>"`.
pub const PROVIDER_LOCAL: &str = "local";

// ---- resource-based authorization ----

mod permission;
pub use self::permission::Permission;

mod resource_type;
pub use self::resource_type::ResourceType;

mod principal_type;
pub use self::principal_type::PrincipalType;

mod principal_kind;
pub use self::principal_kind::PrincipalKind;

// ---- request/response DTOs ----

fn deserialize_platform_role_patch<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<PlatformRole>>, D::Error> {
    Option::<PlatformRole>::deserialize(deserializer).map(Some)
}

fn validate_human_platform_role(role: Option<PlatformRole>) -> Result<(), ValidationError> {
    if role.is_some_and(|role| role != PlatformRole::Admin) {
        return Err(ValidationError::new(
            "platform_role",
            "human platform access must be admin or null",
        ));
    }
    Ok(())
}

mod grant;
pub use grant::Grant;

mod team;
pub use team::Team;

mod create_team_request;
pub use create_team_request::CreateTeamRequest;

mod update_team_request;
pub use update_team_request::UpdateTeamRequest;

mod add_team_member_request;
pub use add_team_member_request::AddTeamMemberRequest;

mod create_grant_request;
pub use create_grant_request::CreateGrantRequest;

mod user;
pub use user::User;

mod user_identity;
pub use user_identity::UserIdentity;

mod user_identity_put_request;
pub use user_identity_put_request::UserIdentityPutRequest;

mod user_view;
pub use user_view::UserView;

mod local_credential;
pub use local_credential::LocalCredential;

mod api_key;
pub use api_key::ApiKey;

mod api_key_record;
pub use api_key_record::ApiKeyRecord;

mod auth_session;
pub use auth_session::AuthSession;

mod auth_session_summary;
pub use auth_session_summary::AuthSessionSummary;

mod personal_api_key_scope;
pub use personal_api_key_scope::PersonalApiKeyScope;

mod claims;
pub use claims::Claims;

mod replica_claims;
pub use replica_claims::ReplicaClaims;

mod auth_context;
pub use auth_context::AuthContext;

mod login_request;
pub use login_request::LoginRequest;

mod auth_config_response;
pub use auth_config_response::AuthConfigResponse;

mod login_response;
pub use login_response::LoginResponse;

mod refresh_request;
pub use refresh_request::RefreshRequest;

mod create_user_request;
pub use create_user_request::CreateUserRequest;

mod update_user_request;
pub use update_user_request::UpdateUserRequest;

mod update_current_user_request;
pub use update_current_user_request::UpdateCurrentUserRequest;

mod change_password_request;
pub use change_password_request::ChangePasswordRequest;

mod create_personal_api_key_request;
pub use create_personal_api_key_request::CreatePersonalApiKeyRequest;

mod create_api_key_request;
pub use create_api_key_request::CreateApiKeyRequest;

mod update_api_key_request;
pub use update_api_key_request::UpdateApiKeyRequest;

mod create_api_key_response;
pub use create_api_key_response::CreateApiKeyResponse;

mod agent_enrollment_token;
pub use agent_enrollment_token::AgentEnrollmentToken;

mod agent_enrollment_token_record;
pub use agent_enrollment_token_record::AgentEnrollmentTokenRecord;

mod agent_machine_enrollment;
pub use agent_machine_enrollment::AgentMachineEnrollment;

mod create_agent_enrollment_token_request;
pub use create_agent_enrollment_token_request::CreateAgentEnrollmentTokenRequest;

mod create_agent_enrollment_token_response;
pub use create_agent_enrollment_token_response::CreateAgentEnrollmentTokenResponse;

mod agent_enrollment_request_body;
pub use agent_enrollment_request_body::AgentEnrollmentRequestBody;

mod enroll_agent_request;
pub use enroll_agent_request::EnrollAgentRequest;

mod enroll_agent_response;
pub use enroll_agent_response::EnrollAgentResponse;
