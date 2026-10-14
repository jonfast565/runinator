//! IPC contains only desktop capabilities; service commands belong to the shared HTTP transport.

use std::collections::BTreeSet;

#[test]
fn native_registry_matches_desktop_capabilities() {
    let adapter = include_str!("../../src/ui/adapters/tauri/command-runtime.ts");
    let native_commands = adapter
        .split_once("const NATIVE_COMMANDS")
        .unwrap()
        .1
        .split_once("]);")
        .unwrap()
        .0;
    let expected = native_commands
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix('"')?
                .split_once('"')
                .map(|(name, _)| name)
        })
        .chain(["get_service_status"])
        .collect::<BTreeSet<_>>();
    let registered = include_str!("app.rs")
        .lines()
        .filter_map(|line| {
            let (_, name) = line.trim().strip_suffix(',')?.rsplit_once("::")?;
            Some(name)
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(registered, expected);
}
