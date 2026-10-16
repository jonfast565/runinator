// RIS (full reset). xterm queues write() data but applies reset() immediately, so an out-of-band
// reset could run before earlier queued output and leave that output above the redrawn screen.
// Sending the reset in-band keeps it ordered with everything already written.
const FULL_RESET = "\x1bc";

/**
 * Returns the data that moves a terminal showing `rendered` to show `content`: just the appended
 * tail when the new screen extends the old one, otherwise an in-band reset plus a full redraw.
 */
export function terminalUpdate(rendered: string, content: string): string {
  if (content.startsWith(rendered)) {
    return content.slice(rendered.length);
  }

  return `${FULL_RESET}${content}`;
}
