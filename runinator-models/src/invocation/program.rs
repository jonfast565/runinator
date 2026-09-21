//! the stack-oriented program form and the continuation that freezes a run of it.

use super::*;

mod invocation_instruction;
pub use self::invocation_instruction::InvocationInstruction;

mod callable_target;
pub use self::callable_target::CallableTarget;

mod effect_class;
pub use self::effect_class::EffectClass;

/// the key a closure handle is stored under on the operand stack.
pub const CLOSURE_HANDLE_KEY: &str = "$closure";

/// build the operand-stack handle for a closure at `index`.
pub fn closure_handle(index: usize) -> Value {
    let mut map = crate::value::Map::new();
    map.insert(CLOSURE_HANDLE_KEY.to_string(), Value::from(index as i64));
    Value::Object(map)
}

/// read a closure handle's index back out of a value.
pub fn closure_handle_index(value: &Value) -> Option<usize> {
    value
        .get(CLOSURE_HANDLE_KEY)
        .and_then(|inner| inner.as_i64())
        .and_then(|index| usize::try_from(index).ok())
}

mod invocation_program;
pub use invocation_program::InvocationProgram;

mod call_policy;
pub use call_policy::CallPolicy;

mod call_retry;
pub use call_retry::CallRetry;

mod invocation_continuation;
pub use invocation_continuation::InvocationContinuation;

mod invocation_frame;
pub use invocation_frame::InvocationFrame;

mod higher_order_state;
pub use higher_order_state::HigherOrderState;

mod recorded_local;
pub use recorded_local::RecordedLocal;

mod closure_cell;
pub use closure_cell::ClosureCell;
