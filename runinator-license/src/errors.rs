use runinator_platform::errors::ErrorDescriptor;

pub const INVALID: ErrorDescriptor =
    ErrorDescriptor::new("LICENSE001", "license.invalid", "Invalid license");
pub const REQUIRED: ErrorDescriptor =
    ErrorDescriptor::new("LICENSE002", "license.required", "License required");
pub const EXPIRED: ErrorDescriptor =
    ErrorDescriptor::new("LICENSE003", "license.expired", "License expired");
pub const LIMIT: ErrorDescriptor =
    ErrorDescriptor::new("LICENSE004", "license.limit", "License limit exceeded");

pub const DICTIONARY: &[ErrorDescriptor] = &[INVALID, REQUIRED, EXPIRED, LIMIT];
