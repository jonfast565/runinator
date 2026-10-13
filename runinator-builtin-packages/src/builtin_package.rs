/// Source release embedded in the control-plane binary, ready for content-addressed publication.
pub struct BuiltinPackage {
    pub manifest: &'static str,
    pub archive: &'static [u8],
    pub digest: &'static str,
}
