//! Bundled source releases. This crate has no provider execution dependencies.
mod builtin_package;
pub use builtin_package::BuiltinPackage;

include!(concat!(env!("OUT_DIR"), "/packages.rs"));
