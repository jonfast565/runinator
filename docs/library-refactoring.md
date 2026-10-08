# Library refactoring runner

Run `node scripts/refactor-libraries.mjs --list` to discover Cargo workspace
library targets, or `node scripts/refactor-libraries.mjs` to refactor every
library sequentially. Each library pass is one step: run only its unit tests
with `cargo test -p <crate> --lib`, then commit and push its changes. Supply crate
names to run a subset. Binary-only packages
and the TypeScript application are outside this library sweep.

The default is GPT-6.1 Sol with low reasoning effort (Light). Override the model
with `RUNINATOR_CODEX_MODEL`. Codex CLI must be installed and authenticated.
The runner requires a clean checkout on `main`, verifies each changed library,
commits it, and pushes to `origin/main`. Failures stop the sweep and preserve
changes for inspection. Temporary logs contain each prompt, event stream, and
final report; the runner prints their directory. Progress includes elapsed time,
completed counts, live agent messages and commands, and a heartbeat every 30
seconds during AI work. Each completed change reports its commit. To resume, fix the failure and
commit pending changes, then supply the remaining crate names.

Each pass may edit its library and `runinator-platform`, with required lockfile
updates. Scope is instructed in the prompt and audited after execution; it is
not a filesystem security boundary. Reusable environment/process/time helpers
may move to platform; domain helpers retain their established owner. Public and
feature-gated code requires usage evidence before removal. Agents cannot commit
or deploy. The runner does not run integration or workspace tests. macOS cleanup
follows the last library pass, as required by repository guidance.
