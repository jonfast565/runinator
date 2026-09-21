/// the binary comparison a condition leaf applies between its left and right operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Equals,
    NotEquals,
    Contains,
    In,
    StartsWith,
    EndsWith,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
}

impl CompareOp {
    /// the wire key for this comparator (the object key that carries the right operand).
    pub fn key(self) -> &'static str {
        match self {
            CompareOp::Equals => "equals",
            CompareOp::NotEquals => "not_equals",
            CompareOp::Contains => "contains",
            CompareOp::In => "in",
            CompareOp::StartsWith => "starts_with",
            CompareOp::EndsWith => "ends_with",
            CompareOp::GreaterThan => "greater_than",
            CompareOp::GreaterThanOrEqual => "greater_than_or_equal",
            CompareOp::LessThan => "less_than",
            CompareOp::LessThanOrEqual => "less_than_or_equal",
        }
    }

    /// the comparator for a wire key, in the same precedence order the evaluator checks.
    pub fn from_key(key: &str) -> Option<CompareOp> {
        let op = match key {
            "equals" => CompareOp::Equals,
            "not_equals" => CompareOp::NotEquals,
            "contains" => CompareOp::Contains,
            "in" => CompareOp::In,
            "starts_with" => CompareOp::StartsWith,
            "ends_with" => CompareOp::EndsWith,
            "greater_than" => CompareOp::GreaterThan,
            "greater_than_or_equal" => CompareOp::GreaterThanOrEqual,
            "less_than" => CompareOp::LessThan,
            "less_than_or_equal" => CompareOp::LessThanOrEqual,
            _ => return None,
        };
        Some(op)
    }

    // the comparators in the exact order the evaluator probes them, so parsing is unambiguous.
    pub(in super::super) const ORDER: [CompareOp; 10] = [
        CompareOp::Equals,
        CompareOp::NotEquals,
        CompareOp::Contains,
        CompareOp::In,
        CompareOp::StartsWith,
        CompareOp::EndsWith,
        CompareOp::GreaterThan,
        CompareOp::GreaterThanOrEqual,
        CompareOp::LessThan,
        CompareOp::LessThanOrEqual,
    ];
}
