#[derive(Clone)]
pub(super) struct EditorField {
    pub(super) label: String,
    pub(super) hint: String,
    pub(super) value: String,
    pub(super) placeholder: String,
    pub(super) boolean: bool,
}
