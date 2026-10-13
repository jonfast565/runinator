use super::process_identity::ProcessIdentity;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Records descendants while the root lives, including children that create their own session.
pub(super) struct ProcessDescendants {
    root: u32,
    tracked: Arc<Mutex<BTreeMap<u32, ProcessIdentity>>>,
    done: Arc<AtomicBool>,
    monitor: Option<JoinHandle<()>>,
}
impl ProcessDescendants {
    pub fn start(root: u32) -> Self {
        let tracked = Arc::new(Mutex::new(BTreeMap::new()));
        let done = Arc::new(AtomicBool::new(false));
        discover(root, &tracked);
        let records = tracked.clone();
        let complete = done.clone();
        let monitor = thread::spawn(move || {
            while !complete.load(Ordering::Acquire) {
                discover(root, &records);
                thread::sleep(Duration::from_millis(20));
            }
        });
        Self {
            root,
            tracked,
            done,
            monitor: Some(monitor),
        }
    }
    pub fn terminate(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(monitor) = self.monitor.take() {
            let _ = monitor.join();
        }
        discover(self.root, &self.tracked);
        // Stop known writers before killing them so the final scan can include their last children.
        signal_group(self.root, stop_signal());
        for _ in 0..3 {
            let current = snapshot();
            if let Ok(records) = self.tracked.lock() {
                for identity in records.values().filter(|identity| {
                    current
                        .get(&identity.pid)
                        .is_some_and(|now| now.started == identity.started)
                }) {
                    signal(identity.pid, stop_signal());
                }
            }
            discover(self.root, &self.tracked);
        }
        let current = snapshot();
        if let Ok(records) = self.tracked.lock() {
            for identity in records.values().filter(|identity| {
                current
                    .get(&identity.pid)
                    .is_some_and(|now| now.started == identity.started)
            }) {
                signal(identity.pid, 9);
            }
        }
        signal_group(self.root, 9);
    }
}
impl Drop for ProcessDescendants {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(monitor) = self.monitor.take() {
            let _ = monitor.join();
        }
    }
}
fn discover(root: u32, tracked: &Mutex<BTreeMap<u32, ProcessIdentity>>) {
    let snapshot = snapshot();
    let Ok(mut records) = tracked.lock() else {
        return;
    };
    let mut parents = records
        .iter()
        .filter_map(|(pid, old)| {
            snapshot
                .get(pid)
                .filter(|now| now.started == old.started)
                .map(|_| *pid)
        })
        .collect::<std::collections::BTreeSet<_>>();
    parents.insert(root);
    loop {
        let mut added = false;
        for identity in snapshot.values() {
            if identity.pid != root
                && parents.contains(&identity.parent)
                && parents.insert(identity.pid)
            {
                records.insert(identity.pid, identity.clone());
                added = true;
            }
        }
        if !added {
            break;
        }
    }
}
#[cfg(target_os = "linux")]
fn native_snapshot() -> BTreeMap<u32, ProcessIdentity> {
    let started = Instant::now();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return BTreeMap::new();
    };
    let mut result = BTreeMap::new();
    for entry in entries.flatten() {
        if started.elapsed() > Duration::from_millis(100) {
            break;
        }
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(bytes) = crate::filesystem::read_file_limited(&entry.path().join("stat"), 8 * 1024)
        else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let Some((_, fields)) = text.rsplit_once(')') else {
            continue;
        };
        let fields = fields.split_whitespace().collect::<Vec<_>>();
        let Some(parent) = fields.get(1).and_then(|parent| parent.parse().ok()) else {
            continue;
        };
        let Some(started) = fields.get(19) else {
            continue;
        };
        result.insert(
            pid,
            ProcessIdentity {
                pid,
                parent,
                started: started.to_string(),
            },
        );
    }
    result
}
#[cfg(not(target_os = "linux"))]
fn native_snapshot() -> BTreeMap<u32, ProcessIdentity> {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,lstart="])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return BTreeMap::new();
    };
    let output = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || crate::filesystem::read_limited(&mut stdout, 1024 * 1024))
    });
    let deadline = Instant::now() + Duration::from_millis(250);
    loop {
        if child.try_wait().ok().flatten().is_some() {
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    let _ = child.wait();
    let Some(Ok(Ok(bytes))) = output.map(|output| output.join()) else {
        return BTreeMap::new();
    };
    String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|line| {
            let mut columns = line.split_whitespace();
            let pid = columns.next()?.parse().ok()?;
            let parent = columns.next()?.parse().ok()?;
            Some((
                pid,
                ProcessIdentity {
                    pid,
                    parent,
                    started: columns.collect::<Vec<_>>().join(" "),
                },
            ))
        })
        .collect()
}
#[cfg(target_os = "linux")]
fn stop_signal() -> i32 {
    19
}
#[cfg(not(target_os = "linux"))]
fn stop_signal() -> i32 {
    17
}
fn signal(pid: u32, value: i32) {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    if let Ok(pid) = i32::try_from(pid) {
        unsafe {
            kill(pid, value);
        }
    }
}
fn signal_group(pid: u32, value: i32) {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    if let Ok(pid) = i32::try_from(pid) {
        unsafe {
            kill(-pid, value);
        }
    }
}

fn snapshot() -> BTreeMap<u32, ProcessIdentity> {
    use std::sync::OnceLock;
    type TimedSnapshot = (Instant, BTreeMap<u32, ProcessIdentity>);
    static LATEST: OnceLock<Mutex<Option<TimedSnapshot>>> = OnceLock::new();
    let Ok(mut cached) = LATEST.get_or_init(|| Mutex::new(None)).lock() else {
        return BTreeMap::new();
    };
    if let Some((updated, snapshot)) = &*cached
        && updated.elapsed() < Duration::from_millis(20)
    {
        return snapshot.clone();
    }
    let snapshot = native_snapshot();
    *cached = Some((Instant::now(), snapshot.clone()));
    snapshot
}
