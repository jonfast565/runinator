use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub use runinator_data_export::data_export::TableData;

mod column_kind;
pub use self::column_kind::ColumnKind;

mod step_outcome;
pub use self::step_outcome::StepOutcome;

/// render a json value for the all-strings table shape. strings pass through unquoted and
/// null becomes empty, matching what a spreadsheet reader expects.
fn stringify(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        other => other.to_string(),
    }
}

mod column_info;
pub use column_info::ColumnInfo;

mod row_set;
pub use row_set::RowSet;

mod exec_outcome;
pub use exec_outcome::ExecOutcome;

mod column_summary;
pub use column_summary::ColumnSummary;

mod table_info;
pub use table_info::TableInfo;
