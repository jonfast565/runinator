use super::*;
use futures_util::{FutureExt, future::LocalBoxFuture};

// a command owns a snapshot while awaiting I/O; only the UI loop commits its result.
pub(super) struct OperationJob {
    pub generation: u64,
    pub future: LocalBoxFuture<'static, (State, Result<bool, Error>)>,
}

impl OperationJob {
    pub fn new(mut state: State, key: KeyEvent, generation: u64) -> Self {
        Self {
            generation,
            future: async move {
                let result = state.handle_input(key).await;
                (state, result)
            }
            .boxed_local(),
        }
    }
}
