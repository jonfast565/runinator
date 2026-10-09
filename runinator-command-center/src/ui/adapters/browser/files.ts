export function downloadBlob(fileName: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  URL.revokeObjectURL(url);
}

export function downloadTextFile(fileName: string, contents: string, mimeType = "text/plain") {
  downloadBlob(fileName, new Blob([contents], { type: mimeType }));
}

export function pickFileFromBrowser(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.style.display = "none";
    document.body.appendChild(input);
    let settled = false;
    input.addEventListener("change", () => {
      settled = true;
      const file = input.files?.[0] ?? null;
      input.remove();
      resolve(file);
    });

    window.addEventListener("focus", function onFocus() {
      window.removeEventListener("focus", onFocus);
      setTimeout(() => {
        if (settled) {
          return;
        }

        input.remove();
        resolve(null);
      }, 250);
    });
    input.click();
  });
}

export function downloadUrl(fileName: string, url: string) {
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  anchor.rel = "noreferrer";
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
}

/** Browser directory selection paths retain their components for validation. */
export function relativeFilePath(file: Pick<File, "name" | "webkitRelativePath">): string {
  return (file.webkitRelativePath || file.name).replace(/\\/g, "/").replace(/^\/+/, "");
}

export function workflowUploadSelectionError(
  files: Pick<File, "name" | "webkitRelativePath">[],
): string {
  const paths = files.map(relativeFilePath);
  const invalid = paths.find(
    (path) =>
      !path ||
      path.length > 512 ||
      path.split("/").some((part) => !part || part === "." || part === ".."),
  );
  if (invalid !== undefined) {
    return `“${invalid || "Unnamed file"}” does not have a valid relative path.`;
  }
  return new Set(paths).size === paths.length
    ? ""
    : "The selection contains duplicate relative file paths.";
}
