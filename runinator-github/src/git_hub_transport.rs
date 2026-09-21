use super::*;

#[derive(Clone)]
pub(super) enum GitHubTransport {
    Http {
        client: reqwest::Client,
        token: String,
        api_root: Url,
    },
    Cli {
        token: Option<String>,
        timeout: Duration,
        max_output_bytes: usize,
    },
}
