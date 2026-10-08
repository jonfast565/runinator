use runinator_platform::cancellation_token::CancellationToken;
mod errors;

use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, ToSocketAddrs},
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::{Method, Url, redirect};
use runinator_models::json;
use runinator_models::providers::ActionAuthenticationAlternative;
use runinator_models::providers::ActionAuthenticationMetadata;
use runinator_models::providers::ActionMetadata;
use runinator_models::providers::ExecutionProfileSupport;
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::ProviderRuntimeMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_platform::{
    env,
    http::{self, RequestBody, RequestSpec, response_headers, status_expected},
};
use runinator_plugin::provider::Provider;
use serde::Deserialize;

use errors::{
    FORBIDDEN_TARGET, INVALID_PARAMS, INVALID_RESPONSE, REQUEST_FAILED, UNEXPECTED_STATUS,
};

const ALLOWED_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"];
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

fn default_body_format() -> String {
    "json".into()
}

fn execute_request(
    request: &ProviderExecutionRequest,
    params: RequestParams,
) -> Result<TaskExecutionResult, SendableError> {
    execute_request_with_allowed_hosts(request, params, configured_allowed_hosts())
}

fn execute_request_with_allowed_hosts(
    request: &ProviderExecutionRequest,
    params: RequestParams,
    allowed_hosts: BTreeSet<String>,
) -> Result<TaskExecutionResult, SendableError> {
    let method = params.method.to_ascii_uppercase();
    if !ALLOWED_METHODS.contains(&method.as_str()) {
        return Err(INVALID_PARAMS.error(format!("unsupported method '{method}'")));
    }
    let method =
        Method::from_bytes(method.as_bytes()).map_err(|error| INVALID_PARAMS.error(error))?;
    let url = Url::parse(&params.url).map_err(|error| INVALID_PARAMS.error(error))?;
    validate_target(&url, &allowed_hosts)?;

    let timeout = Duration::from_secs(
        params
            .timeout_seconds
            .unwrap_or(request.timeout_secs.max(1) as u64)
            .min(request.timeout_secs.max(1) as u64)
            .max(1),
    );
    let client = http::timed_blocking_client_builder(timeout, None)
        .redirect(redirect_policy(params.follow_redirects, allowed_hosts))
        .user_agent("runinator-http")
        .build()
        .map_err(|error| REQUEST_FAILED.error(error))?;

    let mut spec = RequestSpec::new(method, url);
    spec.query = params
        .query
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    spec.headers = http::header_map(
        params
            .headers
            .iter()
            .chain(&request.credential_injections.headers)
            .map(|(name, value)| (name.as_str(), value.as_str())),
    )
    .map_err(|error| INVALID_PARAMS.error(error.detail()))?;
    spec.body = request_body(&params)?;
    let outbound = http::build_blocking(&client, spec)
        .map_err(|error| INVALID_PARAMS.error(error.detail()))?;
    let started = Instant::now();
    let response =
        http::send_blocking(&client, outbound).map_err(|error| REQUEST_FAILED.error(error))?;
    finish_response(response, params.expect_status.as_deref(), started)
}

fn redirect_policy(follow_redirects: bool, allowed_hosts: BTreeSet<String>) -> redirect::Policy {
    if !follow_redirects {
        return redirect::Policy::none();
    }
    redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.error("too many redirects");
        }
        match validate_target(attempt.url(), &allowed_hosts) {
            Ok(()) => attempt.follow(),
            Err(_) => attempt.stop(),
        }
    })
}

fn finish_response(
    response: reqwest::blocking::Response,
    expected_status: Option<&[u16]>,
    started: Instant,
) -> Result<TaskExecutionResult, SendableError> {
    let status = response.status().as_u16();
    let headers = response_headers(response.headers());
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bytes =
        http::read_blocking_limited(response, MAX_RESPONSE_BYTES).map_err(|error| match error {
            http::HttpError::ResponseTooLarge(_) => {
                INVALID_RESPONSE.error("response exceeded 16 MiB")
            }
            error => INVALID_RESPONSE.error(error.detail()),
        })?;
    let body = decode_response_body(&content_type, &bytes)?;
    if !status_expected(status, expected_status) {
        return Err(UNEXPECTED_STATUS.error(format!("received status {status}")));
    }

    Ok(TaskExecutionResult {
        message: Some(format!("HTTP request completed with status {status}")),
        output_json: Some(json!({
            "response": {
                "status": status,
                "headers": headers,
                "body": body,
                "duration_ms": started.elapsed().as_millis() as u64,
            }
        })),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

fn request_body(params: &RequestParams) -> Result<Option<RequestBody>, SendableError> {
    let Some(body) = &params.body else {
        return Ok(None);
    };
    let body = match params.body_format.as_str() {
        "json" => RequestBody::Json(body.clone().into()),
        "form" => {
            let object = body
                .as_object()
                .ok_or_else(|| INVALID_PARAMS.error("form body must be an object"))?;
            let values = object
                .iter()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string()),
                    )
                })
                .collect::<BTreeMap<_, _>>();
            RequestBody::Form(values.into_iter().collect())
        }
        "text" => RequestBody::Text(
            body.as_str()
                .ok_or_else(|| INVALID_PARAMS.error("text body must be a string"))?
                .to_owned(),
        ),
        "bytes" => {
            let encoded = body
                .as_str()
                .ok_or_else(|| INVALID_PARAMS.error("bytes body must be a base64 string"))?;
            RequestBody::Bytes(
                runinator_platform::encoding::base64_decode(encoded).map_err(|error| {
                    INVALID_PARAMS.error(format!(
                        "invalid base64 body: {}",
                        runinator_platform::encoding::base64_error_legacy(&error)
                    ))
                })?,
            )
        }
        other => return Err(INVALID_PARAMS.error(format!("unsupported body_format '{other}'"))),
    };
    Ok(Some(body))
}

fn decode_response_body(content_type: &str, bytes: &[u8]) -> Result<Value, SendableError> {
    if content_type.contains("json") {
        return serde_json::from_slice::<serde_json::Value>(bytes)
            .map(Value::from)
            .map_err(|error| {
                INVALID_RESPONSE.error(format!("response declared JSON but was invalid: {error}"))
            });
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(Value::String(text.to_owned())),
        Err(_) => Ok(json!({
            "base64": runinator_platform::encoding::base64_encode(bytes),
            "encoding": "base64",
        })),
    }
}

fn configured_allowed_hosts() -> BTreeSet<String> {
    env::string("RUNINATOR_HTTP_ALLOWED_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_ascii_lowercase())
        .collect()
}

fn validate_target(url: &Url, allowed_hosts: &BTreeSet<String>) -> Result<(), SendableError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(FORBIDDEN_TARGET.error("only http and https URLs are permitted"));
    }
    let host = url
        .host_str()
        .ok_or_else(|| FORBIDDEN_TARGET.error("URL must include a host"))?
        .to_ascii_lowercase();
    if allowed_hosts.contains(&host) {
        return Ok(());
    }
    let port = url
        .port_or_known_default()
        .ok_or_else(|| FORBIDDEN_TARGET.error("URL must include a resolvable port"))?;
    let addresses = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|error| FORBIDDEN_TARGET.error(format!("could not resolve target: {error}")))?
        .collect::<Vec<_>>();
    if addresses.is_empty()
        || addresses
            .iter()
            .any(|address| private_address(address.ip()))
    {
        return Err(FORBIDDEN_TARGET.error(
            "private, loopback, link-local, and metadata targets require an explicit host allowlist",
        ));
    }
    Ok(())
}

fn private_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_unspecified()
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

mod http_provider;
pub use http_provider::HttpProvider;

mod request_params;
use request_params::RequestParams;
