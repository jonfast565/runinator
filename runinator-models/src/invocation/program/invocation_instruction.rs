use super::*;

/// one instruction.
///
/// the set is deliberately small: everything the surface language offers is either a value, a name,
/// a call, or a jump. keeping it small is what makes the vm auditable and the continuation cheap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum InvocationInstruction {
    /// push a constant.
    Const { value: Value },
    /// Pop `len` values and build an array in source order.
    Array { len: usize },
    /// Pop one value for each key and build an object in source order.
    Object { keys: Vec<String> },
    /// resolve a reference against the context and push it.
    LoadRef { reference: Value },
    /// push a local binding's current value.
    LoadLocal { name: String },
    /// pop a value and bind it to a local.
    StoreLocal { name: String },
    /// pop `argc` values (left to right) and call `target`, pushing the result.
    ///
    /// a pure or local call resolves in place; a durable one is where the vm yields.
    Call {
        target: CallableTarget,
        argc: usize,
        /// named-argument labels, positionally aligned with the trailing arguments.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        names: Vec<String>,
        /// the call-site policy from a `with { … }` postfix, when the author wrote one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        policy: Option<Box<CallPolicy>>,
    },
    /// Apply a closure across a collection. The VM keeps the iteration state in the continuation so
    /// a lambda may itself suspend on a durable call.
    HigherOrder { name: String, argc: usize },
    /// pop a callee value (a closure) and `argc` arguments, apply, push the result.
    Apply { argc: usize },
    /// push a closure capturing the current locals.
    Closure {
        params: Vec<String>,
        body: InvocationProgram,
    },
    /// pop a value; jump to `target` when it is falsy.
    JumpIfFalse { target: usize },
    /// jump unconditionally.
    Jump { target: usize },
    /// pop a value and return it from the program.
    Return,
    /// move this thread of control to a graph node.
    Goto { target: String },
    /// discard the top of the stack.
    Pop,
}
