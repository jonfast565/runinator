use super::RuntimeAdapter;

/// Arbitrary languages opt into the same ABI with explicit commands and an explicit container image.
pub(super) struct CommandAdapter;
impl RuntimeAdapter for CommandAdapter {
    fn family(&self) -> &'static str {
        "command"
    }
    fn default_image(&self, _: &str) -> String {
        String::new()
    }
    fn shim_filename(&self) -> &'static str {
        ""
    }
    fn shim_source(&self) -> &'static str {
        ""
    }
    fn command(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
}
