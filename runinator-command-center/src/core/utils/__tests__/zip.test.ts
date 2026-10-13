import { describe, expect, it } from "vitest";
import { createZip, readZipTextEntry, readZipEntries, MAX_EDITABLE_ARCHIVE_BYTES } from "../zip";

// minimal store-only zip reader: walk the end-of-central-directory record and pull each entry back
// out by its local header so we can assert the writer round-trips names and contents.
async function readZip(blob: Blob): Promise<Map<string, string>> {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  const view = new DataView(bytes.buffer);
  const eocd = bytes.length - 22;
  expect(view.getUint32(eocd, true)).toBe(0x06054b50);
  const count = view.getUint16(eocd + 10, true);
  let offset = view.getUint32(eocd + 16, true);
  const decoder = new TextDecoder();
  const out = new Map<string, string>();

  for (let i = 0; i < count; i += 1) {
    expect(view.getUint32(offset, true)).toBe(0x02014b50);
    const size = view.getUint32(offset + 20, true);
    const nameLen = view.getUint16(offset + 28, true);
    const extraLen = view.getUint16(offset + 30, true);
    const commentLen = view.getUint16(offset + 32, true);
    const localOffset = view.getUint32(offset + 42, true);
    const name = decoder.decode(bytes.subarray(offset + 46, offset + 46 + nameLen));
    // jump to the local header to find where the file data starts.
    expect(view.getUint32(localOffset, true)).toBe(0x04034b50);
    const localNameLen = view.getUint16(localOffset + 26, true);
    const localExtraLen = view.getUint16(localOffset + 28, true);
    const dataStart = localOffset + 30 + localNameLen + localExtraLen;
    out.set(name, decoder.decode(bytes.subarray(dataStart, dataStart + size)));
    offset += 46 + nameLen + extraLen + commentLen;
  }

  return out;
}

describe("createZip", () => {
  it("round-trips entry names and contents", async () => {
    const blob = createZip([
      { name: "pack.rexrapm", content: '{"version":1}' },
      { name: "hello.rexrap", content: "workflow Hello {}\n" },
    ]);
    const entries = await readZip(blob);
    expect(entries.get("pack.rexrapm")).toBe('{"version":1}');
    expect(entries.get("hello.rexrap")).toBe("workflow Hello {}\n");
  });

  it("preserves unicode content", async () => {
    const blob = createZip([{ name: "u.rexrap", content: "héllo → wörld" }]);
    const entries = await readZip(blob);
    expect(entries.get("u.rexrap")).toBe("héllo → wörld");
  });
});

describe("complete source archive reading", () => {
  it("reads every file from deflated ZIP archives", async () => {
    const archive = Uint8Array.from(
      atob(
        "UEsDBBQAAAAIAE1zTV1wgihwDgAAAAwAAAAJAAAAc291cmNlLnB5S8wrLk8tUrBVMDHiAgBQSwMEFAAAAAgATXNNXUCn3YEFAAAAAwAAAAoAAABiaW5hcnkuZGF0Y/jfAABQSwECFAMUAAAACABNc01dcIIocA4AAAAMAAAACQAAAAAAAAAAAAAAgAEAAAAAc291cmNlLnB5UEsBAhQDFAAAAAgATXNNXUCn3YEFAAAAAwAAAAoAAAAAAAAAAAAAAIABNQAAAGJpbmFyeS5kYXRQSwUGAAAAAAIAAgBvAAAAYgAAAAAA",
      ),
      (character) => character.charCodeAt(0),
    ).buffer;
    const entries = await readZipEntries(archive);
    expect(new TextDecoder().decode(entries[0].content)).toBe("answer = 42\n");
    expect(entries[1].content).toEqual(new Uint8Array([0, 255, 128]));
  });

  it("round-trips every binary and UTF-8 file without lossy text decoding", async () => {
    const archive = await createZip(
      [{ name: "assets/é.bin", content: new Uint8Array([0, 255, 128]) }],
      { deterministic: true },
    ).arrayBuffer();
    expect(await readZipEntries(archive)).toEqual([
      { name: "assets/é.bin", content: new Uint8Array([0, 255, 128]) },
    ]);
  });
  it("rejects corruption, duplicate paths and incomplete directories", async () => {
    const archive = await createZip([{ name: "a", content: "payload" }]).arrayBuffer();
    const corrupted = archive.slice(0);
    new Uint8Array(corrupted)[31] ^= 1;
    await expect(readZipEntries(corrupted)).rejects.toThrow("damaged file");
    await expect(readZipEntries(archive.slice(0, -1))).rejects.toThrow();
    const duplicates = await createZip([
      { name: "a", content: "" },
      { name: "a", content: "" },
    ]).arrayBuffer();
    await expect(readZipEntries(duplicates)).rejects.toThrow("duplicate");
  });
  it("rejects symlinks and declared expansion beyond the editor budget before allocation", async () => {
    const archive = await createZip([{ name: "a", content: "payload" }]).arrayBuffer();
    const central = new DataView(archive).getUint32(archive.byteLength - 6, true);
    const linked = archive.slice(0);
    new DataView(linked).setUint32(central + 38, 0o120777 << 16, true);
    await expect(readZipEntries(linked)).rejects.toThrow("linked");
    const huge = archive.slice(0);
    new DataView(huge).setUint32(central + 24, MAX_EDITABLE_ARCHIVE_BYTES + 1, true);
    await expect(readZipEntries(huge)).rejects.toThrow("expanded source limit");
  });
});

describe("readZipTextEntry", () => {
  const archive = () =>
    createZip([
      { name: "pkg/src/main.py", content: "print('hi')\n" },
      { name: "pkg/runinator-package.json", content: '{"name":"images"}' },
    ]).arrayBuffer();

  it("finds an entry by name, wherever it sits in the tree", async () => {
    const entry = await readZipTextEntry(
      await archive(),
      (name) => name.split("/").pop() === "runinator-package.json",
    );

    expect(entry).toEqual({ name: "pkg/runinator-package.json", text: '{"name":"images"}' });
  });

  it("reports nothing when no entry matches", async () => {
    expect(await readZipTextEntry(await archive(), (name) => name === "absent")).toBeNull();
  });

  it("reports nothing for bytes that are not an archive", async () => {
    expect(
      await readZipTextEntry(new TextEncoder().encode("not a zip").buffer, () => true),
    ).toBeNull();
  });
});
