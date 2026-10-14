use std::collections::BTreeMap;
/// A request to Runinator's fenced host-process service.
#[derive(Default)]
pub struct ProcessRequest {
    pub argv: Vec<String>,
    pub cwd: Option<String>,
    pub environment: BTreeMap<String, String>,
    pub remove_environment: Vec<String>,
}
