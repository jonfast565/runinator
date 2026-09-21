/// which router a `match`-family statement lowers to: `switch` cases, a `toggle` on/off, or a
/// `percentage` weighted split. carried on `MatchStmt` so all three reuse the same arm plumbing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchMode {
    Cases,
    Toggle,
    Percentage,
}
