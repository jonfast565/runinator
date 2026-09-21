use super::*;

/// what kind of thing a name resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallableKind {
    /// a `std` library function dispatched through `IntrinsicLibrary`.
    Intrinsic,
    /// a `std` function taking a lambda, evaluated by the vm itself because applying a lambda needs
    /// the evaluator and the context that a plain library call does not have.
    HigherOrder,
    /// a function defined in the module under compilation.
    Local,
    /// a provider action.
    Provider { provider: String, function: String },
    /// a published packaged function.
    Packaged { binding: Box<FunctionBinding> },
}
