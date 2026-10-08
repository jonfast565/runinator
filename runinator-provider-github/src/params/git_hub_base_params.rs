#[allow(unused_imports)]
use super::*;

#[derive(Deserialize)]
pub(crate) struct GitHubBaseParams {
    pub owner: String,
    pub repo: String,
}

impl GitHubBaseParams {
    pub(crate) fn repository(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }
}
