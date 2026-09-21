/// why a call's arguments could not be bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgumentBindError {
    UnknownCallable(String),
    UnknownParameter { callable: String, parameter: String },
    DuplicateParameter { callable: String, parameter: String },
    MissingParameter { callable: String, parameter: String },
}

impl std::fmt::Display for ArgumentBindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCallable(name) => write!(f, "unknown function '{name}'"),
            Self::UnknownParameter {
                callable,
                parameter,
            } => write!(f, "'{callable}' has no parameter '{parameter}'"),
            Self::DuplicateParameter {
                callable,
                parameter,
            } => write!(f, "'{callable}' got '{parameter}' twice"),
            Self::MissingParameter {
                callable,
                parameter,
            } => write!(f, "'{callable}' is missing required '{parameter}'"),
        }
    }
}
