# CLI family guidance

- Applies to `runinator-ctl`, `runinator-ctl-core`, and `runinator-ctl-wasm`.
- `runinator-ctl-core` owns the clap command tree and portable console language. Native CLI,
  console `:` commands, MCP, and browser WASM derive from it. Do not add another verb table,
  parser, usage model, validator, completer, or hand-written MCP schema.
- CLI and console commands share `src/commands/repl.rs` parsing and `commands::run_command`;
  `catalog.rs` derives help, values, defaults, and usage from clap. Only console-local
  `META_COMMANDS` are separate.
- Browser TypeScript commands are execution adapters only. Native process/filesystem/MCP
  functions stay native; WASM is neither a PTY nor a process launcher.
- Read `src/commands/mcp/AGENTS.md` for MCP changes and `../runinator-tui/AGENTS.md` for
  the full-screen console/dashboard. Pack application uses `../runinator-pack/AGENTS.md`.
- Test changed command surfaces with `cargo test -p runinator-ctl`,
  `cargo test -p runinator-ctl-core`, and `cargo test -p runinator-ctl-wasm` as applicable.
  Command-tree changes need native, MCP schema/argv, and WASM catalog/completion coverage.
