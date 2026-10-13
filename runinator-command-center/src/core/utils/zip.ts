// dependency-free ZIP writing and bounded complete archive reading.
//
// the writer stores (no compression) and is enough to bundle a few small text files — an exported
// `.rexrapm` pack and its `.rexrap` sources — into one downloadable archive.
//
// the complete reader preserves binary files and verifies stored/deflated entries for package
// source drafts. the manifest picker reports unsupported archives as nothing found, allowing the
// archive publish dialog to request an explicit manifest.

export interface ZipEntry {
  name: string;
  content: string | Uint8Array;
}

const crcTable = (() => {
  const table = new Uint32Array(256);

  for (let n = 0; n < 256; n += 1) {
    let c = n;

    for (let k = 0; k < 8; k += 1) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }

    table[n] = c >>> 0;
  }

  return table;
})();

function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;

  for (const byte of bytes) {
    crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  }

  return (crc ^ 0xffffffff) >>> 0;
}

// dos-format modification time/date, as the zip local/central headers expect.
function dosDateTime(date: Date): { time: number; date: number } {
  const time =
    ((date.getHours() & 0x1f) << 11) |
    ((date.getMinutes() & 0x3f) << 5) |
    ((date.getSeconds() >> 1) & 0x1f);
  const day =
    (((date.getFullYear() - 1980) & 0x7f) << 9) |
    (((date.getMonth() + 1) & 0x0f) << 5) |
    (date.getDate() & 0x1f);
  return { time, date: day };
}

function toBytes(content: string | Uint8Array): Uint8Array {
  return typeof content === "string" ? new TextEncoder().encode(content) : content;
}

// build a store-only zip archive blob from the given entries.
export function createZip(entries: ZipEntry[], options: { deterministic?: boolean } = {}): Blob {
  const now = options.deterministic ? { time: 0, date: 33 } : dosDateTime(new Date());
  const encoder = new TextEncoder();
  const localChunks: Uint8Array[] = [];
  const centralChunks: Uint8Array[] = [];
  let offset = 0;

  for (const entry of entries) {
    const nameBytes = encoder.encode(entry.name);
    const data = toBytes(entry.content);
    const crc = crc32(data);

    const local = new DataView(new ArrayBuffer(30 + nameBytes.length));
    local.setUint32(0, 0x04034b50, true);
    local.setUint16(4, 20, true); // version needed
    local.setUint16(6, 0x800, true); // utf-8 names
    local.setUint16(8, 0, true); // method: store
    local.setUint16(10, now.time, true);
    local.setUint16(12, now.date, true);
    local.setUint32(14, crc, true);
    local.setUint32(18, data.length, true); // compressed size
    local.setUint32(22, data.length, true); // uncompressed size
    local.setUint16(26, nameBytes.length, true);
    local.setUint16(28, 0, true); // extra length
    const localBytes = new Uint8Array(local.buffer);
    localBytes.set(nameBytes, 30);

    const central = new DataView(new ArrayBuffer(46 + nameBytes.length));
    central.setUint32(0, 0x02014b50, true);
    central.setUint16(4, 0x314, true); // unix, zip 2.0
    central.setUint16(6, 20, true); // version needed
    central.setUint16(8, 0x800, true); // utf-8 names
    central.setUint16(10, 0, true); // method: store
    central.setUint16(12, now.time, true);
    central.setUint16(14, now.date, true);
    central.setUint32(16, crc, true);
    central.setUint32(20, data.length, true);
    central.setUint32(24, data.length, true);
    central.setUint16(28, nameBytes.length, true);
    central.setUint16(30, 0, true); // extra length
    central.setUint16(32, 0, true); // comment length
    central.setUint16(34, 0, true); // disk number start
    central.setUint16(36, 0, true); // internal attrs
    central.setUint32(38, 0o100644 << 16, true); // regular file, fixed permissions
    central.setUint32(42, offset, true); // local header offset
    const centralBytes = new Uint8Array(central.buffer);
    centralBytes.set(nameBytes, 46);

    localChunks.push(localBytes, data);
    centralChunks.push(centralBytes);
    offset += localBytes.length + data.length;
  }

  const centralSize = centralChunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(4, 0, true); // disk number
  end.setUint16(6, 0, true); // disk with central directory
  end.setUint16(8, entries.length, true); // records on this disk
  end.setUint16(10, entries.length, true); // total records
  end.setUint32(12, centralSize, true);
  end.setUint32(16, offset, true); // central directory offset
  end.setUint16(20, 0, true); // comment length

  const chunks = [...localChunks, ...centralChunks, new Uint8Array(end.buffer)];
  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const combined = new Uint8Array(total);
  let cursor = 0;

  for (const chunk of chunks) {
    combined.set(chunk, cursor);
    cursor += chunk.length;
  }

  return new Blob([combined], { type: "application/zip" });
}

const END_OF_CENTRAL_DIRECTORY = 0x06054b50;
const CENTRAL_FILE_HEADER = 0x02014b50;
const LOCAL_FILE_HEADER = 0x04034b50;

/// the largest an end-of-central-directory record can be: the fixed 22 bytes plus a comment of at
/// most 65535.
const MAX_END_RECORD = 22 + 0xffff;

const STORED = 0;
const DEFLATED = 8;

/// one entry read back out of an archive.
export interface ZipTextEntry {
  name: string;
  text: string;
}

export interface ZipBinaryEntry {
  name: string;
  content: Uint8Array;
}

export const MAX_EDITABLE_ARCHIVE_BYTES = 64 * 1024 * 1024;
const MAX_EDITABLE_ENTRIES = 10_000;

// a complete read for source editing must fail on unsupported or damaged entries rather than
// silently losing a file when the operator publishes the draft.
export async function readZipEntries(archive: ArrayBuffer): Promise<ZipBinaryEntry[]> {
  if (archive.byteLength > MAX_EDITABLE_ARCHIVE_BYTES) {
    throw new Error("Source editing supports archives up to 64 MiB.");
  }

  const view = new DataView(archive);
  const end = findEndRecord(view);

  if (end === null || view.getUint16(end + 4, true) || view.getUint16(end + 6, true)) {
    throw new Error("The package is not a supported single-volume ZIP archive.");
  }

  const count = view.getUint16(end + 10, true);
  const centralSize = view.getUint32(end + 12, true);
  let at = view.getUint32(end + 16, true);

  if (
    count > MAX_EDITABLE_ENTRIES ||
    view.getUint16(end + 8, true) !== count ||
    at + centralSize !== end ||
    end + 22 + view.getUint16(end + 20, true) !== archive.byteLength
  ) {
    throw new Error("The package ZIP directory is invalid or exceeds the source editor limits.");
  }

  const entries: ZipBinaryEntry[] = [];
  const names = new Set<string>();
  let expanded = 0;

  for (let index = 0; index < count; index += 1) {
    if (at + 46 > end || view.getUint32(at, true) !== CENTRAL_FILE_HEADER) {
      throw new Error("The package ZIP directory is damaged.");
    }

    const flags = view.getUint16(at + 8, true);
    const method = view.getUint16(at + 10, true);
    const checksum = view.getUint32(at + 16, true);
    const compressed = view.getUint32(at + 20, true);
    const size = view.getUint32(at + 24, true);
    const nameLength = view.getUint16(at + 28, true);
    const next =
      at + 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
    const local = view.getUint32(at + 42, true);
    const mode = view.getUint32(at + 38, true) >>> 16;

    if (
      next > end ||
      flags & ~0x80e ||
      ![STORED, DEFLATED].includes(method) ||
      view.getUint16(at + 34, true) ||
      (mode & 0xf000) === 0xa000
    ) {
      throw new Error("Encrypted, linked, or unsupported ZIP entries cannot be edited.");
    }

    const name = new TextDecoder("utf-8", { fatal: true }).decode(
      new Uint8Array(archive, at + 46, nameLength),
    );
    at = next;

    if (names.has(name)) {
      throw new Error("The package contains duplicate ZIP paths.");
    }

    names.add(name);

    if (local + 30 > view.byteLength || view.getUint32(local, true) !== LOCAL_FILE_HEADER) {
      throw new Error("The package ZIP file header is damaged.");
    }

    const localNameLength = view.getUint16(local + 26, true);
    const start = local + 30 + localNameLength + view.getUint16(local + 28, true);

    if (start + compressed > end - centralSize || expanded + size > MAX_EDITABLE_ARCHIVE_BYTES) {
      throw new Error("The package exceeds the 64 MiB expanded source limit or is damaged.");
    }

    if (
      view.getUint16(local + 8, true) !== method ||
      view.getUint16(local + 6, true) !== flags ||
      start > archive.byteLength ||
      decodeName(archive, local + 30, localNameLength) !== name
    ) {
      throw new Error("The package ZIP headers disagree.");
    }

    const data = new Uint8Array(archive, start, compressed);
    const content = method === STORED ? data.slice() : await inflateEntry(data, size);

    if (content.byteLength !== size || crc32(content) !== checksum) {
      throw new Error("The package contains a damaged file: " + name);
    }

    expanded += size;

    if (name.endsWith("/") && size > 0) {
      throw new Error("A package directory contains an unsupported data payload.");
    }

    if (!name.endsWith("/")) {
      entries.push({ name, content });
    }
  }

  if (at !== end) {
    throw new Error("The package ZIP directory is incomplete.");
  }

  return entries;
}

async function inflateEntry(data: Uint8Array, size: number): Promise<Uint8Array> {
  const stream = new Blob([new Uint8Array(data)])
    .stream()
    .pipeThrough(new DecompressionStream("deflate-raw"));
  const reader = stream.getReader();
  const output = new Uint8Array(size);
  let at = 0;

  try {
    for (;;) {
      const chunk = await reader.read();

      if (chunk.done) {
        break;
      }

      if (at + chunk.value.byteLength > size) {
        throw new Error("A package file exceeds its declared expanded size.");
      }

      output.set(chunk.value, at);
      at += chunk.value.byteLength;
    }
  } finally {
    await reader.cancel();
  }

  if (at !== size) {
    throw new Error("A package file has an incomplete compressed payload.");
  }

  return output;
}

/// the first entry whose name satisfies `matches`, decoded as utf-8 text.
export async function readZipTextEntry(
  archive: ArrayBuffer,
  matches: (name: string) => boolean,
): Promise<ZipTextEntry | null> {
  try {
    const entry = (await readZipEntries(archive)).find((entry) => matches(entry.name));
    return entry ? { name: entry.name, text: new TextDecoder().decode(entry.content) } : null;
  } catch {
    return null;
  }
}

// the record is at the end of the file, after a comment of unknown length, so it is found by
// scanning backwards for its signature.
function findEndRecord(view: DataView): number | null {
  const floor = Math.max(0, view.byteLength - MAX_END_RECORD);

  for (let at = view.byteLength - 22; at >= floor; at -= 1) {
    if (view.getUint32(at, true) === END_OF_CENTRAL_DIRECTORY) {
      return at;
    }
  }

  return null;
}

function decodeName(archive: ArrayBuffer, at: number, length: number): string {
  return new TextDecoder().decode(new Uint8Array(archive, at, length));
}
