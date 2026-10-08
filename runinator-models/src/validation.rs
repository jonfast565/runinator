//! Adapters from the Runinator value representation to platform validation.
use crate::value::Value;
use runinator_platform::validation::{Validate, ValidationError, ValueTree, dynamic_value};

impl Validate for Value {
    fn validate(&self) -> Result<(), ValidationError> {
        dynamic_value("payload", self)
    }
}

impl ValueTree for Value {
    fn array_items(&self) -> impl Iterator<Item = &Self> {
        self.as_array().into_iter().flatten()
    }
    fn object_entries(&self) -> impl Iterator<Item = (&str, &Self)> {
        self.as_object()
            .into_iter()
            .flat_map(|object| object.iter())
            .map(|(key, value)| (key.as_str(), value))
    }
}
