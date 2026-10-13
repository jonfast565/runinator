pub use runinator_package_runtime::errors::*;

impl runinator_platform::errors::ProviderErrors for crate::PackagesProvider {
    fn error_dictionary() -> &'static [runinator_platform::errors::ErrorDescriptor] {
        DICTIONARY
    }
}
