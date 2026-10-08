//! GitHub CLI action argument and input preparation.
use super::*;

pub(super) fn action_command(
    request: &ProviderExecutionRequest,
) -> Result<(Vec<String>, Option<Vec<u8>>), SendableError> {
    let mut stdin = None;
    let args = match request.action_function.as_str() {
        "api" => {
            let params: ApiParams =
                runinator_provider_support::parse_params(request, &errors::INVALID_PARAMS)?;
            let method = params.method.trim().to_ascii_uppercase();
            if !matches!(method.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE") {
                return Err(
                    errors::INVALID_PARAMS.error(format!("unsupported HTTP method '{method}'"))
                );
            }
            let mut args = vec!["api".into(), params.endpoint, "--method".into(), method];
            for (name, value) in params.headers {
                args.extend(["--header".into(), format!("{name}: {value}")]);
            }
            append_hostname(&mut args, params.hostname);
            if params.paginate {
                args.extend(["--paginate".into(), "--slurp".into()]);
            }
            if let Some(body) = params.body {
                args.extend(["--input".into(), "-".into()]);
                stdin = Some(serde_json::to_vec(&body)?);
            }
            args
        }
        "graphql" => {
            let params: GraphqlParams =
                runinator_provider_support::parse_params(request, &errors::INVALID_PARAMS)?;
            let mut body = serde_json::Map::new();
            body.insert("query".into(), Value::String(params.query));
            body.insert("variables".into(), serde_json::to_value(params.variables)?);
            stdin = Some(serde_json::to_vec(&Value::Object(body))?);
            let mut args = vec!["api".into(), "graphql".into(), "--input".into(), "-".into()];
            append_hostname(&mut args, params.hostname);
            args
        }
        "run" => {
            let params: RunParams =
                runinator_provider_support::parse_params(request, &errors::INVALID_PARAMS)?;
            let Some(command) = params.args.first().map(String::as_str) else {
                return Err(errors::INVALID_PARAMS.error("args must not be empty"));
            };
            if !ALLOWED_COMMANDS.contains(&command) {
                return Err(errors::COMMAND_REJECTED
                    .error(format!("command family '{command}' is not allowed")));
            }
            params.args
        }
        other => return Err(errors::UNSUPPORTED_ACTION.error(other)),
    };
    Ok((args, stdin))
}

fn append_hostname(args: &mut Vec<String>, hostname: Option<String>) {
    let Some(hostname) = hostname.filter(|value| !value.trim().is_empty()) else {
        return;
    };
    args.extend(["--hostname".into(), hostname]);
}

#[cfg(test)]
#[path = "action_command_tests.rs"]
mod tests;
