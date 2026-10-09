use super::*;
#[path = "adapter_poll_tests/poll_runner.rs"]
mod poll_runner;
use poll_runner::PollRunner;

fn poll() -> AdapterPoll {
    AdapterPoll {
        input: runinator_models::json!({"kind":"github", "request":{"cursor":42}}),
        profile: MaterializedExecutionProfile {
            profile_id: uuid::Uuid::nil(),
            revision: 1,
            root: "unused".into(),
            home: None,
            environment: Default::default(),
        },
        timeout: Duration::from_secs(7),
        cancellation: CancellationToken::new(),
    }
}

#[test]
fn transport_reads_the_response_through_the_process_port() {
    assert_eq!(
        poll().run(&PollRunner::Success).unwrap(),
        runinator_models::json!({"events":[]})
    );
}

#[test]
fn transport_bounds_responses_and_maps_deadlines() {
    assert_eq!(
        poll().run(&PollRunner::Oversized).unwrap_err(),
        "adapter runner response exceeds 1 MiB"
    );
    assert_eq!(
        poll().run(&PollRunner::Timeout).unwrap_err(),
        "adapter poll timed out after 7 seconds"
    );
}

#[test]
fn invalid_input_never_starts_the_transport() {
    let mut poll = poll();
    poll.input = Value::Null;
    assert_eq!(
        poll.run(&PollRunner::Success).unwrap_err(),
        "adapter poll kind is missing"
    );
}

#[test]
fn a_canceled_poll_never_starts_the_process() {
    let poll = poll();
    poll.cancellation.cancel();
    assert_eq!(
        poll.run(&PollRunner::Success).unwrap_err(),
        "adapter poll canceled"
    );
}
