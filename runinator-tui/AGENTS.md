# TUI guidance

- `runinator-tui` owns the full-screen console, transcript, dashboard, and supervisor views;
  `runinator-ctl` supplies commands. Read `src/console/AGENTS.md` for console capture changes.
- Keep terminal drawing, output capture, and transcript logic here rather than in the CLI
  command tree. `--plain` and non-TTY stdout use reedline.
- Run `cargo test -p runinator-tui` for TUI changes. Capture changes require behavioral tests
  on Unix and Windows; a Windows compile check alone cannot verify std-handle behavior.
