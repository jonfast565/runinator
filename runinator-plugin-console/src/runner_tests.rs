//! Shell response and output-stream compatibility.
use super::*;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicUsize;

fn with_temp_dir(test: impl FnOnce(&Path)) {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "runinator-plugin-console-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed),
    ));
    std::fs::create_dir(&path).unwrap();
    test(&path);
    std::fs::remove_dir_all(path).unwrap();
}

fn write_request(path: &Path, parameters: Value) {
    let request = json!({
        "run_id": null,
        "action_name": "Console",
        "action_function": "run",
        "parameters": parameters,
        "timeout_secs": 5,
        "artifact_dir": "",
        "events_jsonl_path": ""
    });
    std::fs::write(path, serde_json::to_vec(&request).unwrap()).unwrap();
}

#[test]
fn command_selection_and_response_remain_compatible() {
    with_temp_dir(|dir| {
        let request_path = dir.join("request.json");
        let response_path = dir.join("response.json");
        for (parameters, command, exit_code) in [
            (json!({"command": "exit 0", "args": "exit 7"}), "exit 0", 0),
            (json!({"args": "exit 7"}), "exit 7", 7),
            (json!({"command": false, "args": "exit 0"}), "exit 0", 0),
            (json!({"command": "", "args": "exit 7"}), "", 0),
        ] {
            write_request(&request_path, parameters);
            assert_eq!(
                execute_request(
                    request_path.to_str().unwrap(),
                    response_path.to_str().unwrap()
                )
                .unwrap(),
                exit_code
            );
            let response: Value =
                serde_json::from_slice(&std::fs::read(&response_path).unwrap()).unwrap();
            assert_eq!(
                response,
                json!({
                    "message": format!("Console command exited with code {exit_code}"),
                    "output_json": {"success": exit_code == 0, "exit_code": exit_code, "command": command},
                    "chunks": [],
                    "artifacts": []
                })
            );
        }
    });
}

#[test]
fn missing_command_preserves_error_and_leaves_response_untouched() {
    with_temp_dir(|dir| {
        let request_path = dir.join("request.json");
        let response_path = dir.join("response.json");
        write_request(&request_path, json!({"command": null, "args": []}));
        std::fs::write(&response_path, "sentinel").unwrap();
        let error = execute_request(
            request_path.to_str().unwrap(),
            response_path.to_str().unwrap(),
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "Console plugin requires a command parameter"
        );
        assert_eq!(std::fs::read_to_string(response_path).unwrap(), "sentinel");
    });
}

#[test]
fn output_threads_preserve_streams_and_stop_on_invalid_utf8() {
    with_temp_dir(|dir| {
        let events_path = dir.join("events.jsonl");
        for is_stderr in [false, true] {
            let thread = spawn_output_thread(
                std::io::Cursor::new(b"first\n\n\xff\nskipped\n"),
                Arc::new(AtomicBool::new(false)),
                is_stderr,
                events_path.to_str().unwrap().to_owned(),
            );
            thread.join().unwrap();
        }
        let events: Vec<Value> = std::fs::read_to_string(events_path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(
            events,
            vec![
                json!({"type": "chunk", "stream": "stdout", "content": "first"}),
                json!({"type": "chunk", "stream": "stdout", "content": ""}),
                json!({"type": "chunk", "stream": "stderr", "content": "first"}),
                json!({"type": "chunk", "stream": "stderr", "content": ""}),
            ]
        );
    });
}

#[test]
fn stopped_output_thread_does_not_create_event_file() {
    with_temp_dir(|dir| {
        let events_path = dir.join("events.jsonl");
        spawn_output_thread(
            std::io::Cursor::new(b"skipped\n"),
            Arc::new(AtomicBool::new(true)),
            false,
            events_path.to_str().unwrap().to_owned(),
        )
        .join()
        .unwrap();
        assert!(!events_path.exists());
    });
}
