use runinator_ctl_core::console;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum Request {
    Catalog,
    Parse { line: String },
    Complete { line: String },
    IsSubmittable { source: String },
}

impl Request {
    pub(crate) fn dispatch(self) -> Result<Value, String> {
        match self {
            Self::Catalog => serde_json::to_value(console::command_specs()),
            Self::Parse { line } => serde_json::to_value(console::parse_line(&line)?),
            Self::Complete { line } => serde_json::to_value(console::complete(&line)),
            Self::IsSubmittable { source } => Ok(Value::Bool(console::is_submittable(&source))),
        }
        .map_err(|error| error.to_string())
    }
}
