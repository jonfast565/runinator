use super::*;

/// the typed form of a workflow expression (the `$ref`/`$concat`/`$call`/`$if`/... json encoding).
/// serializes through `Value` so it is field-ready with byte-identical json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(into = "Value", try_from = "Value")]
pub enum WorkflowExpression {
    Literal(Value),
    Ref(WorkflowValueRef),
    Concat(Vec<WorkflowExpression>),
    Coalesce(Vec<WorkflowExpression>),
    ToString(Box<WorkflowExpression>),
    ToJsonString(Box<WorkflowExpression>),
    // arithmetic ops fold their operands left-to-right; require at least one operand.
    Add(Vec<WorkflowExpression>),
    Sub(Vec<WorkflowExpression>),
    Mul(Vec<WorkflowExpression>),
    Div(Vec<WorkflowExpression>),
    Mod(Vec<WorkflowExpression>),
    Neg(Box<WorkflowExpression>),
    // a call into the intrinsic library, resolved by name at evaluation time.
    Call {
        name: String,
        args: Vec<WorkflowExpression>,
    },
    /// A call retaining trailing named labels; omitted optional parameters stay omitted.
    NamedCall {
        name: String,
        args: Vec<WorkflowExpression>,
        names: Vec<String>,
    },
    // an anonymous function passed to a higher-order intrinsic (map/filter/reduce/...). its body is
    // evaluated per element with the params bound into the `let` slot; it has no standalone value.
    Lambda {
        params: Vec<String>,
        body: Box<WorkflowExpression>,
    },
    // application of an arbitrary callee value to arguments (`(obj.f)(x)`, `fns[0](x)`). the callee
    // evaluates to a first-class closure; a plain named call keeps the leaner `Call` form.
    Apply {
        callee: Box<WorkflowExpression>,
        args: Vec<WorkflowExpression>,
    },
    // a lazy conditional: the condition is evaluated, then only the taken branch is evaluated. this
    // laziness lets a recursive function's base case terminate before the recursive branch runs.
    Cond {
        condition: Box<WorkflowExpression>,
        then: Box<WorkflowExpression>,
        otherwise: Box<WorkflowExpression>,
    },
}
