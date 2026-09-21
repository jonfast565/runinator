use super::*;

/// what a call names.
///
/// the four cases are not interchangeable at runtime — an intrinsic folds in place, a local is a
/// module function, a provider is a broker dispatch, and a packaged function additionally carries
/// the binding that pins it to exact published bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallableTarget {
    /// a `std` library function.
    Intrinsic { name: String },
    /// a function defined in this module.
    Local { name: String },
    /// a provider action, dispatched through the broker.
    Provider { provider: String, function: String },
    /// a published packaged function.
    ///
    /// the binding is carried whole rather than copied field-by-field: it is already the single
    /// source for the pinned version and digest, and decompile renders the call back from it
    /// without consulting a catalog, so a definition reads the same after its package is deleted.
    Packaged { binding: FunctionBinding },
}

impl CallableTarget {
    /// the name an author would recognize, for diagnostics.
    pub fn display_name(&self) -> String {
        match self {
            Self::Intrinsic { name } | Self::Local { name } => name.clone(),
            Self::Provider { provider, function } => format!("{provider}.{function}"),
            Self::Packaged { binding } => {
                format!("{}.{}", binding.provider_name(), binding.export_name)
            }
        }
    }

    /// the packaged binding this target pins, when it is a packaged call.
    pub fn binding(&self) -> Option<&FunctionBinding> {
        match self {
            Self::Packaged { binding } => Some(binding),
            _ => None,
        }
    }
}
