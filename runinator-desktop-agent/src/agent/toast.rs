pub(super) enum Toast {
    Degraded {
        attempt: u32,
        max_attempts: Option<u32>,
    },
    Recovered,
    Disconnected {
        attempts: u32,
    },
    Credential,
}
