use super::StagedPackage;
use runinator_models::value::Value;

#[derive(Debug)]
pub struct PreparedInvocation {
    pub parameters: Value,
    pub package: StagedPackage,
}

impl std::ops::Deref for PreparedInvocation {
    type Target = Value;
    fn deref(&self) -> &Self::Target {
        &self.parameters
    }
}
