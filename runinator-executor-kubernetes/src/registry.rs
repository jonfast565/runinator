use crate::{KubernetesExecutorConfig, errors::PREPARATION};
use base64::Engine;
use runinator_platform::errors::SendableError;

pub(crate) fn reference(image: &str) -> Result<(String, String, String), SendableError> {
    if image.is_empty()
        || image.len() > 512
        || !image
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-/:@".contains(&byte))
    {
        return Err(PREPARATION.error("invalid image reference"));
    }
    let (name, digest) = image
        .split_once('@')
        .map_or((image, None), |(name, digest)| (name, Some(digest)));
    if digest.is_some_and(|digest| !runinator_hash::is_valid_digest(digest)) {
        return Err(PREPARATION.error("image has an invalid digest"));
    }
    let first = name.split('/').next().unwrap_or_default();
    let explicit =
        name.contains('/') && (first.contains('.') || first.contains(':') || first == "localhost");
    let (host, path) = if explicit {
        name.split_once('/')
            .ok_or_else(|| PREPARATION.error("image registry has no repository"))?
    } else {
        ("registry-1.docker.io", name)
    };
    let host = if host == "docker.io" {
        "registry-1.docker.io"
    } else {
        host
    };
    let (repository, tag) = path.rsplit_once(':').unwrap_or((path, "latest"));
    let repository = if host == "registry-1.docker.io" && !repository.contains('/') {
        format!("library/{repository}")
    } else {
        repository.into()
    };
    let host_name = host.split(':').next().unwrap_or_default();
    let valid_host = host_name.split('.').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            && !part.starts_with('-')
            && !part.ends_with('-')
    }) && host
        .split_once(':')
        .is_none_or(|(_, port)| port.parse::<u16>().is_ok_and(|port| port > 0));
    let valid_repository = repository.split('/').all(|part| {
        !part.is_empty()
            && part
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
            && part
                .as_bytes()
                .last()
                .is_some_and(u8::is_ascii_alphanumeric)
            && part.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
            })
    });
    let valid_tag = !tag.is_empty()
        && tag.len() <= 128
        && tag
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte));
    if !valid_host || !valid_repository || !valid_tag {
        return Err(PREPARATION.error("invalid image repository"));
    }
    Ok((host.into(), repository, digest.unwrap_or(tag).into()))
}

pub async fn image_digest(
    config: &KubernetesExecutorConfig,
    image: &str,
) -> Result<String, SendableError> {
    let (registry, repository, tag) = reference(image)?;
    let local_registry = config.registry.split('/').next().unwrap_or_default();
    let scheme = if config.registry_http && registry == local_registry {
        "http"
    } else {
        "https"
    };
    let url = format!("{scheme}://{registry}/v2/{repository}/manifests/{tag}");
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|error| PREPARATION.error(error))?;
    let accept = "application/vnd.oci.image.index.v1+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.docker.distribution.manifest.v2+json";
    let auth = credentials(config, &registry)?;
    let mut request = client.get(&url).header("Accept", accept);
    if let Some((user, password)) = &auth {
        request = request.basic_auth(user, Some(password));
    }
    let mut response = request
        .send()
        .await
        .map_err(|error| PREPARATION.error(error))?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        let challenge = response
            .headers()
            .get("www-authenticate")
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| PREPARATION.error("registry requires authentication"))?;
        let fields = challenge
            .strip_prefix("Bearer ")
            .ok_or_else(|| PREPARATION.error("unsupported registry authentication"))?;
        let field = |key: &str| {
            fields
                .split(',')
                .find_map(|part| {
                    part.trim()
                        .strip_prefix(&format!("{key}=\""))
                        .and_then(|value| value.strip_suffix('"'))
                })
                .map(str::to_owned)
        };
        let realm =
            field("realm").ok_or_else(|| PREPARATION.error("registry bearer realm is missing"))?;
        let realm = authentication_realm(&realm, &url, auth.is_some())?;
        let mut token_request = client.get(realm).query(&[
            ("service", field("service").unwrap_or_default()),
            ("scope", field("scope").unwrap_or_default()),
        ]);
        if let Some((user, password)) = &auth {
            token_request = token_request.basic_auth(user, Some(password));
        }
        let token_response = token_request
            .send()
            .await
            .map_err(|error| PREPARATION.error(error))?
            .error_for_status()
            .map_err(|error| PREPARATION.error(error))?;
        let value: serde_json::Value =
            serde_json::from_slice(&bounded_body(token_response, 1024 * 1024).await?)
                .map_err(|_| PREPARATION.error("invalid registry token response"))?;
        let token = value["token"]
            .as_str()
            .or_else(|| value["access_token"].as_str())
            .ok_or_else(|| PREPARATION.error("registry token is missing"))?;
        response = client
            .get(&url)
            .bearer_auth(token)
            .header("Accept", accept)
            .send()
            .await
            .map_err(|error| PREPARATION.error(error))?;
    }
    response
        .error_for_status_ref()
        .map_err(|error| PREPARATION.error(error))?;
    let digest = response
        .headers()
        .get("docker-content-digest")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| PREPARATION.error("registry did not return an immutable digest"))?
        .to_owned();
    if !runinator_hash::is_valid_digest(&digest) || (tag.starts_with("sha256:") && tag != digest) {
        return Err(PREPARATION.error("registry returned an invalid or mismatched image digest"));
    }
    let manifest = bounded_body(response, 8 * 1024 * 1024).await?;
    if runinator_hash::sha256_digest(&manifest) != digest {
        return Err(PREPARATION.error("registry manifest bytes do not match the immutable digest"));
    }
    Ok(format!("{registry}/{repository}@{digest}"))
}
fn credentials(
    config: &KubernetesExecutorConfig,
    registry: &str,
) -> Result<Option<(String, String)>, SendableError> {
    let Some(root) = &config.registry_credentials else {
        return Ok(None);
    };
    let bytes =
        runinator_platform::filesystem::read_file_limited(&root.join("config.json"), 1024 * 1024)?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| PREPARATION.error(error))?;
    let Some(entries) = value["auths"].as_object() else {
        return Ok(None);
    };
    let auth = entries.iter().find(|(key, _)| {
        key.trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches("/v1/")
            .trim_end_matches('/')
            == registry
            || (registry == "registry-1.docker.io" && key.as_str() == "https://index.docker.io/v1/")
    });
    let Some((_, entry)) = auth else {
        return Ok(None);
    };
    let Some(auth) = entry["auth"].as_str() else {
        return Err(PREPARATION.error("registry auth entry requires a session credential"));
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(auth)
        .map_err(|_| PREPARATION.error("invalid registry credentials"))?;
    let value =
        String::from_utf8(bytes).map_err(|_| PREPARATION.error("invalid registry credentials"))?;
    let (user, password) = value
        .split_once(':')
        .ok_or_else(|| PREPARATION.error("invalid registry credentials"))?;
    Ok(Some((user.into(), password.into())))
}
#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;

fn authentication_realm(
    realm: &str,
    registry: &str,
    credentials: bool,
) -> Result<reqwest::Url, SendableError> {
    let realm = reqwest::Url::parse(realm)
        .map_err(|_| PREPARATION.error("invalid registry authentication realm"))?;
    let registry =
        reqwest::Url::parse(registry).map_err(|_| PREPARATION.error("invalid registry URL"))?;
    let same_origin = realm.origin() == registry.origin();
    if !realm.username().is_empty()
        || realm.password().is_some()
        || realm.fragment().is_some()
        || (realm.scheme() != "https" && !(same_origin && registry.scheme() == "http"))
    {
        return Err(PREPARATION.error("registry authentication requires a secure realm"));
    }
    let docker_hub = registry.host_str() == Some("registry-1.docker.io")
        && realm.host_str() == Some("auth.docker.io")
        && realm.port_or_known_default() == Some(443);
    if credentials && !same_origin && !docker_hub {
        return Err(PREPARATION.error(
            "registry credentials cannot be forwarded to a different authentication origin",
        ));
    }
    Ok(realm)
}

async fn bounded_body(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, SendableError> {
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(PREPARATION.error("registry response exceeds byte budget"));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| PREPARATION.error(error))?
    {
        if chunk.len() > limit.saturating_sub(body.len()) {
            return Err(PREPARATION.error("registry response exceeds byte budget"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
