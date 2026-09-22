# MCP command guidance

- Advertise one tool per unblocked clap command. `schema.rs` derives names, descriptions,
  properties, JSON types, enums, and defaults from clap.
- `exec.rs::BLOCKED` is the sole blocked-command list; schema filtering and execution share it.
- Convert tool input to argv and use the normal `repl::parse`/`run_command` path.
- Capture command stdout/stderr in a scratch file, then answer protocol frames on a duplicate
  of real stdout. The file provides a flush/rewind point that a live pipe cannot.
- Only stream replacement is platform-specific (`dup2` on Unix, `SetStdHandle` on Windows).
  Windows needs execution tests: `println!` re-reads the std handle on each write.
