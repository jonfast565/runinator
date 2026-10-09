export function downloadBlob(fileName: string, blob: Blob) {
  const url = URL.createObjectURL(blob);

  try {
    downloadUrl(fileName, url);
  } finally {
    // Let the browser consume the click before releasing its backing bytes.
    setTimeout(() => {
      URL.revokeObjectURL(url);
    }, 0);
  }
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
    let timer: ReturnType<typeof setTimeout> | undefined;

    const settle = (file: File | null) => {
      if (settled) {
        return;
      }

      settled = true;
      clearTimeout(timer);
      window.removeEventListener("focus", onFocus);
      input.removeEventListener("change", onChange);
      input.removeEventListener("cancel", onCancel);
      input.remove();
      resolve(file);
    };

    const onChange = () => {
      settle(input.files?.[0] ?? null);
    };

    const onCancel = () => {
      settle(null);
    };

    const onFocus = () => {
      window.removeEventListener("focus", onFocus);
      timer = setTimeout(() => {
        settle(null);
      }, 250);
    };

    input.addEventListener("change", onChange);
    input.addEventListener("cancel", onCancel);
    window.addEventListener("focus", onFocus);
    input.click();
  });
}

export function downloadUrl(fileName: string, url: string) {
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  anchor.rel = "noreferrer";
  document.body.appendChild(anchor);

  try {
    anchor.click();
  } finally {
    anchor.remove();
  }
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
