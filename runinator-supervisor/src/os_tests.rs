use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

use crate::os::{is_process_running, send_kill, send_terminate};

#[test]
fn lifecycle_helpers_probe_and_stop_children() {
    assert!(is_process_running(std::process::id()));
    for stop in [send_terminate, send_kill] {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        assert!(is_process_running(pid));
        let result = stop(pid);
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result.unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(!status.success());
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("child did not stop before the deadline");
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!is_process_running(pid));
        stop(pid).unwrap();
    }
}
