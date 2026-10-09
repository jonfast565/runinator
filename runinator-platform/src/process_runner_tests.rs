//! process completion, cancellation, and blocked-input deadlines.
use super::*;

#[test]
fn canceled_request_does_not_spawn() {
    let token = CancellationToken::new();
    token.cancel();
    let result = NativeProcessRunner.run(ProcessRequest {
        command: &mut Command::new("missing-command"),
        input: None,
        timeout: Duration::from_secs(1),
        cancellation: &token,
        sink: None,
    });
    assert!(matches!(result, Err(ProcessFailure::Canceled)));
}

#[test]
fn expired_request_does_not_spawn_and_cancellation_keeps_precedence() {
    let token = CancellationToken::new();
    for canceled in [false, true] {
        if canceled {
            token.cancel();
        }
        let result = NativeProcessRunner.run(ProcessRequest {
            command: &mut Command::new("runinator-missing-command-expired-budget"),
            input: None,
            timeout: Duration::ZERO,
            cancellation: &token,
            sink: None,
        });
        if canceled {
            assert!(matches!(result, Err(ProcessFailure::Canceled)));
        } else {
            assert!(matches!(result, Err(ProcessFailure::TimedOut)));
        }
    }
}

#[cfg(unix)]
#[test]
fn captures_both_streams_and_nonzero_exit() {
    let mut command = Command::new("sh");
    command.args(["-c", "cat; echo problem >&2; exit 7"]);
    let result = NativeProcessRunner
        .run(ProcessRequest {
            command: &mut command,
            input: Some(b"input\n".to_vec()),
            timeout: Duration::from_secs(2),
            cancellation: &CancellationToken::new(),
            sink: None,
        })
        .unwrap();
    assert_eq!(result.status.code(), Some(7));
    assert_eq!(result.output.stdout, "input\n");
    assert_eq!(result.output.stderr, "problem\n");
}

#[cfg(unix)]
#[test]
fn deadline_interrupts_blocked_stdin() {
    let started = Instant::now();
    let mut command = Command::new("sleep");
    command.arg("10");
    let result = NativeProcessRunner.run(ProcessRequest {
        command: &mut command,
        input: Some(vec![b'x'; 1024 * 1024]),
        timeout: Duration::from_millis(50),
        cancellation: &CancellationToken::new(),
        sink: None,
    });
    assert!(matches!(result, Err(ProcessFailure::TimedOut)));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[cfg(unix)]
#[test]
fn cancellation_during_execution_terminates_a_blocked_process() {
    let token = CancellationToken::new();
    let cancel = token.clone();
    let trigger = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        cancel.cancel();
    });
    let started = Instant::now();
    let result = NativeProcessRunner.run(ProcessRequest {
        command: &mut {
            let mut command = Command::new("sleep");
            command.arg("10");
            command
        },
        input: Some(vec![b'x'; 1024 * 1024]),
        timeout: Duration::from_secs(5),
        cancellation: &token,
        sink: None,
    });
    trigger.join().unwrap();
    assert!(matches!(result, Err(ProcessFailure::Canceled)));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[cfg(unix)]
#[test]
fn dropping_child_guard_terminates_and_reaps_the_child() {
    let child = Command::new("sleep").arg("30").spawn().unwrap();
    let id = child.id();
    drop(ChildGuard(child));
    let still_exists = Command::new("kill")
        .args(["-0", &id.to_string()])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(
        !still_exists,
        "child survived or remained a zombie after drop"
    );
}
