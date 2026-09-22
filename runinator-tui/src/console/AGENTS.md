# Full-screen console guidance

- Command modules keep ordinary stdout/stderr. `capture.rs` redirects both into a pipe; its
  reader appends to the transcript and never prints or stops early. Closing its read end makes
  later `println!` fail with a broken pipe. Replay the transcript on exit for shell scrollback.
- Ratatui draws through the screen returned by `Capture::install`, not `io::stdout()`.
  Avoid `Terminal::clear` or startup operations that wait for a cursor-position reply.
- Handle keyboard scrolling before the editor. Mouse-wheel hit testing and drawing share
  `render::bands` layout arithmetic.
- Keep capture/transcript logic under `src/console/`; platform handle replacement belongs
  under `src/console/capture/`. On Windows, draw through active `CONOUT$`/`CONIN$`, restore
  the UTF-8 output code page, and avoid a startup duplicate bound to an old screen buffer.
