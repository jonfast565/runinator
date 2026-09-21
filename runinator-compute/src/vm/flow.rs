use super::*;

pub(super) enum Flow {
    /// advance to the next instruction.
    Next,
    /// the instruction already set the instruction pointer.
    Jumped,
    /// the invocation is done with this step.
    Step(InvocationStep),
}
