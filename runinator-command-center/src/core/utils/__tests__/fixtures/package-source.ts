import type { CodePackage, PackageManifest, PackageVersion } from "../../../domain/models";

export const sourcePackage: CodePackage = {
  id: "p",
  namespace: "demo",
  name: "tools",
  created_at: "",
  updated_at: "",
};
export const sourceManifestFixture: PackageManifest = {
  name: "tools",
  namespace: "demo",
  description: "Editable tools",
  runtime: { runtime: "python3.14.7", execution: "host" },
  exports: [{ name: "answer", handler: "actions.answer", input: [], output: [] }],
  provider: {
    name: "tools",
    metadata: { credential_scopes: ["tools.read"], execution_profile: "unsupported" },
    actions: [
      {
        function_name: "answer",
        description: "Answer",
        parameters: [],
        results: [],
        credential_scopes: ["tools.read"],
      },
    ],
  },
};
export const sourceVersion: PackageVersion = {
  id: "v1",
  package_id: "p",
  version: 1,
  artifact_digest: "",
  runtime: sourceManifestFixture.runtime,
  created_at: "",
};

export function sourceEntries() {
  return [
    {
      name: "runinator-package.json",
      content: new TextEncoder().encode(JSON.stringify(sourceManifestFixture)),
    },
    { name: "actions.py", content: new TextEncoder().encode("def answer(): return 1\n") },
    {
      name: "requirements.lock",
      content: new TextEncoder().encode("library==1 --hash=sha256:abc\n"),
    },
    { name: "assets/raw.bin", content: new Uint8Array([0, 0xff, 0x80, 13]) },
  ];
}
