#[derive(Clone, Copy)]
pub(super) enum ProfileCommand {
    SelectPrevious,
    SelectNext,
    Select(usize),
    Approve,
    ApproveAll,
    Revoke,
}
