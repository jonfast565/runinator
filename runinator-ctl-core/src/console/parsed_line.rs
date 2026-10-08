use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParsedLine {
    Empty,
    Command {
        path: Vec<String>,
        args: Vec<String>,
        raw_args: Vec<String>,
        flags: BTreeMap<String, Vec<String>>,
        switches: Vec<String>,
        json: bool,
        console_local: bool,
    },
}
