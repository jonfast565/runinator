#[allow(unused_imports)]
use super::*;

pub trait Validate {
    fn validate(&self) -> Result<(), ValidationError>;
}

impl Validate for serde_json::Value {
    fn validate(&self) -> Result<(), ValidationError> {
        dynamic_value("payload", self)
    }
}
