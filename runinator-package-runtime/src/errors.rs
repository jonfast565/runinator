use runinator_platform::errors::ErrorDescriptor;

// numbered error dictionary for package execution.
pub const INVALID_REQUEST: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC001",
    "packages.invalid_request",
    "Invalid package invocation request",
);
pub const UNKNOWN_RUNTIME: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC002",
    "packages.unknown_runtime",
    "Unsupported package runtime",
);
pub const PACKAGE_UNREADABLE: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC003",
    "packages.package_unreadable",
    "Code package could not be read",
);
pub const INVOCATION_FAILED: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC004",
    "packages.invocation_failed",
    "Package invocation failed",
);
pub const INVOCATION_TIMEOUT: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC005",
    "packages.invocation_timeout",
    "Package invocation timed out",
);
pub const INVOCATION_CANCELED: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC006",
    "packages.invocation_canceled",
    "Package invocation canceled",
);
pub const INVALID_OUTPUT: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC007",
    "packages.invalid_output",
    "Package returned invalid output",
);
pub const RUNTIME_UNAVAILABLE: ErrorDescriptor = ErrorDescriptor::new(
    "FUNC008",
    "packages.runtime_unavailable",
    "Container runtime unavailable on this worker",
);

pub const DICTIONARY: &[ErrorDescriptor] = &[
    INVALID_REQUEST,
    UNKNOWN_RUNTIME,
    PACKAGE_UNREADABLE,
    INVOCATION_FAILED,
    INVOCATION_TIMEOUT,
    INVOCATION_CANCELED,
    INVALID_OUTPUT,
    RUNTIME_UNAVAILABLE,
];
