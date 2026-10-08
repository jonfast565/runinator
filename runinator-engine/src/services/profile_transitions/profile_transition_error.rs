use runinator_platform::errors::SendableError;

#[derive(Debug)]
pub enum ProfileTransitionError {
    Conflict(&'static str),
    License(&'static str),
    Invalid(String),
    NotFound,
    Storage(SendableError),
}

impl ProfileTransitionError {
    pub fn message(&self) -> String {
        match self {
            Self::Conflict(message) | Self::License(message) => (*message).into(),
            Self::Invalid(message) => message.clone(),
            Self::NotFound => "no profile transition is active".into(),
            Self::Storage(error) => error.to_string(),
        }
    }
}
impl From<SendableError> for ProfileTransitionError {
    fn from(error: SendableError) -> Self {
        Self::Storage(error)
    }
}
impl std::fmt::Display for ProfileTransitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(
            &crate::errors::PROFILE_TRANSITION_FAILED.error(self.message()),
            f,
        )
    }
}
impl std::error::Error for ProfileTransitionError {}
