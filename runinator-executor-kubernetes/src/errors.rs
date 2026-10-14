use runinator_platform::errors::ErrorDescriptor;
pub const CONFIGURATION: ErrorDescriptor = ErrorDescriptor::new(
    "KEXEC001",
    "kubernetes_executor.configuration",
    "Invalid Kubernetes executor configuration",
);
pub const API: ErrorDescriptor = ErrorDescriptor::new(
    "KEXEC002",
    "kubernetes_executor.api",
    "Kubernetes executor API failed",
);
pub const PREPARATION: ErrorDescriptor = ErrorDescriptor::new(
    "KEXEC003",
    "kubernetes_executor.preparation",
    "Kubernetes image preparation failed",
);
pub const TRANSFER: ErrorDescriptor = ErrorDescriptor::new(
    "KEXEC004",
    "kubernetes_executor.transfer",
    "Kubernetes invocation transfer failed",
);
pub const LIMITS: ErrorDescriptor = ErrorDescriptor::new(
    "KEXEC005",
    "kubernetes_executor.limits",
    "Kubernetes cannot enforce requested limits",
);
pub const DICTIONARY: &[ErrorDescriptor] = &[CONFIGURATION, API, PREPARATION, TRANSFER, LIMITS];
