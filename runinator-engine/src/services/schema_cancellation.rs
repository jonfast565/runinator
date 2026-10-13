use runinator_platform::cancellation_token::CancellationToken;

/// Cancel passive inspection if its requesting future is dropped.
pub(super) struct SchemaCancellation(pub CancellationToken);

impl Drop for SchemaCancellation {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
