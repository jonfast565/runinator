import { describe, expect, it } from "vitest";
import { parseManifest, publishRequest, validatePackageAlias } from "../manifest";

const source = {
  name: "image-tools",
  namespace: "runinator.examples",
  runtime: { runtime: "python3.13" },
  exports: [{ name: "resize", handler: "src.images.resize" }],
};

describe("code package manifests", () => {
  it("requires and preserves a dotted namespace", () => {
    const manifest = parseManifest(JSON.stringify(source));
    expect(publishRequest(manifest, "sha256:abc").package.namespace).toBe("runinator.examples");
  });

  it("rejects the pre-namespace manifest shape", () => {
    const legacy = { name: source.name, runtime: source.runtime, exports: source.exports };
    expect(() => parseManifest(JSON.stringify(legacy))).toThrow("dotted namespace");
  });
  it("preserves host commands and compiler preparation without legacy scripts", () => {
    const runtime = {
      runtime: "custom",
      execution: "host",
      prepare: [["build", "{environment}"]],
      command: ["{environment}/call"],
    };
    const manifest = parseManifest(JSON.stringify({ ...source, runtime }));
    expect(publishRequest(manifest, "sha256:abc").runtime).toEqual(runtime);
    expect(() =>
      parseManifest(
        JSON.stringify({ ...source, runtime: { runtime: "python3.14.7", setup_script: "legacy" } }),
      ),
    ).toThrow("setup_script is unsupported");
  });

  it("rejects invalid preparation argument arrays before uploading an artifact", () => {
    for (const prepare of ["compile", [[]], [["", "argument"]], [["compile", 2]]]) {
      expect(() =>
        parseManifest(JSON.stringify({ ...source, runtime: { runtime: "custom", prepare } })),
      ).toThrow("runtime");
    }
  });

  it("requires an explicit provider action to match the export schema", () => {
    const provider = {
      name: "images",
      actions: [{ function_name: "resize", parameters: [], results: [], credential_scopes: [] }],
    };
    const manifest = parseManifest(JSON.stringify({ ...source, provider }));
    expect(publishRequest(manifest, "sha256:abc").manifest.provider).toEqual(provider);
    expect(() =>
      parseManifest(
        JSON.stringify({
          ...source,
          provider: { ...provider, actions: [{ ...provider.actions[0], function_name: "other" }] },
        }),
      ),
    ).toThrow("must match");
  });

  it("rejects duplicate provider actions that conceal a missing export", () => {
    const manifest = {
      ...source,
      exports: [...source.exports, { name: "inspect", handler: "actions.inspect" }],
      provider: {
        name: "images",
        actions: ["resize", "resize"].map((function_name) => ({
          function_name,
          parameters: [],
          results: [],
          credential_scopes: [],
        })),
      },
    };
    expect(() => parseManifest(JSON.stringify(manifest))).toThrow("exactly once");

    manifest.provider.actions[1].function_name = "inspect";

    expect(() => parseManifest(JSON.stringify(manifest))).not.toThrow();
  });

  it("validates alias overrides and rejects empty declared aliases", () => {
    for (const alias of ["production", "Release_2", "stage-next"]) {
      expect(() => {
        validatePackageAlias(alias);
      }).not.toThrow();
    }

    for (const alias of ["1production", "_production", "prod.stage", "", "a".repeat(65)]) {
      expect(() => {
        validatePackageAlias(alias);
      }).toThrow("alias");
    }

    expect(() => parseManifest(JSON.stringify({ ...source, alias: "" }))).toThrow("alias");
  });
});
