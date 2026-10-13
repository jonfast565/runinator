use super::*;

#[cfg(unix)]
#[test]
fn termination_includes_descendants_that_create_a_new_session() {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
        time::Duration,
    };
    let mut command = Command::new("python3");
    command.args(["-c", "import os,time,sys\npid=os.fork()\nif pid==0:\n os.setsid(); time.sleep(30)\nelse:\n print(pid,flush=True); time.sleep(30)"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = ProcessTreeGuard::spawn(&mut command).unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut text = String::new();
    reader.read_line(&mut text).unwrap();
    let descendant: u32 = text.trim().parse().unwrap();
    std::thread::sleep(Duration::from_millis(60));
    child.terminate();
    assert!(child.try_wait().unwrap().is_some());
    for _ in 0..50 {
        let status = Command::new("ps")
            .args(["-o", "stat=", "-p", &descendant.to_string()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&status.stdout);
        if state.trim().is_empty() || state.trim_start().starts_with('Z') {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("escaped-session descendant {descendant} remained runnable");
}

#[cfg(unix)]
#[test]
fn dropping_a_process_group_closes_pipes_held_by_ordinary_children() {
    use std::{
        io::Read,
        process::Stdio,
        time::{Duration, Instant},
    };
    let mut command = Command::new("sh");
    command
        .args(["-c", "sleep 30 & wait"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = ProcessTreeGuard::spawn(&mut command).unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let start = Instant::now();
    std::thread::sleep(Duration::from_millis(30));
    drop(child);
    let mut bytes = Vec::new();
    stdout.read_to_end(&mut bytes).unwrap();
    assert!(start.elapsed() < Duration::from_secs(2));
}
