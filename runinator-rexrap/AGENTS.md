# REXRAP family guidance

- Applies to `runinator-rexrap`, `runinator-rexrap-{syntax,sema,codegen,ide}`.
- Dependency order: syntax → sema → codegen → facade; IDE uses the facade analysis seam.
  Dependencies never point back upward.

## Ownership

- Syntax (`../runinator-rexrap-syntax/src/`): grammar, AST, parser, comments, formatter,
  includes, and errors. It knows text/AST and may depend on models, not graph diagnostics.
- Sema (`../runinator-rexrap-sema/src/`): namespaces, desugaring, registry, purity, types,
  diagnostics, `CompileOptions`, `TypePolicy`, and `WorkflowSignature`; no runtime artifact.
- Codegen (`../runinator-rexrap-codegen/src/`): lowering and decompilation, including their
  round-trip contract.
- Facade (`src/`): public assembly/re-exports, unified `.rrx` container, analysis seam, and
  cross-stage tests. Ordinary consumers use the facade, not lower crates.
- IDE (`../runinator-rexrap-ide/src/`): completion/hover through `src/analysis.rs`; add a facade
  seam instead of reaching into a core crate.
- Shared graph validation belongs to `runinator-workflows`; lower REXRAP crates use
  `runinator-compute` for expressions and must not depend on workflows.
- Cross-stage items are `pub`; other helpers stay `pub(crate)`. All four core crates emit
  `RexRapError`; the sole `REXRAP` dictionary is `runinator-rexrap-syntax/src/errors.rs`.

## Language invariants

- `.rrx` is the only authored pack extension. `parse_rrx_blocks` separates workflow, pipeline,
  settings, package-manifest, and test blocks.
- Grammar covers valid programs, not malformed JSON graphs; do not add degenerate conditions or
  unmatched parallel joins. A workflow has one runtime `do { ... }`; `let` is its only binding.
- Outgoing edges use one attached `routes { ... }` whose arms `continue` to a target. `end` and
  `fail` are generated terminals; named `join` continuations are explicit.
- `compute { ... }` lowers to resumable invocation instructions. Package calls retain exact release
  bindings and argument labels, including calls inside ordinary `fn` bodies. Effectful functions
  may only be invoked from resumable compute programs.
- Attributes are prefixes: `@id`, `@skip`, `@lock`, `@deadline` describe graph nodes;
  `@timeout`, `@retry`, `@tags`, `@mcp`, `@runner`, `@idempotent`, `@reentry` describe execution.
  No fluent postfix form. Compensation attributes go between `compensate` and its call.
- Asyncness belongs to the call site: plain calls bind `T`, `async <call>` binds `task[T]` for
  `await`/`detach`. `task fn` inlines a runtime region with substituted parameters and
  call-site-namespaced labels; ordinary `fn` bodies use expressions or compute statements.
- A sole `...params` package-action argument passes the whole input object without creating
  absent optional fields. Static header aliases retain their existing spread semantics.
- `group_async_launches` joins consecutive independent launches on first handle consumption;
  one launch remains an ordinary node.
- Header cron/defaults live in definition metadata; the web importer materializes managed
  triggers. Pipelines lower to `PipelineBundle`; the importer resolves/upserts them and reconciles
  chained triggers by pipeline id. Pipelines do not execute themselves.

## Source and verification

- Authored source is never persisted. Packs hold compiled definitions; the editor shows
  decompiled text. `decompile_with_spans` emits text and byte ranges from one rendering; never
  store source positions in compiled modules or apply offsets to another rendering.
- Preserve every representable node/field through parse, lower, format, and decompile. Update IDE
  completion for new authoring syntax. Comments attach by reliable anchor starts and `own_line`;
  nested braces define boundaries, not pest spans containing trivia.
- Keep cross-stage round-trip and format-idempotence tests in the facade. For syntax changes cover
  parser, lowering, and decompile, including terse/explicit forms when both exist.
- Run `cargo test -p runinator-rexrap` and
  `cargo check -p runinator-rexrap-syntax -p runinator-rexrap-sema -p runinator-rexrap-codegen`.
