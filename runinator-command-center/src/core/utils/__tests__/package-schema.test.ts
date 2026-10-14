import { describe, expect, it } from "vitest";
import { packageSchemaSources } from "../package-schema";

const entry = (name: string, text: string) => ({ name, content: new TextEncoder().encode(text) });

describe("package schema sources", () => {
  it("includes native type and signature files while excluding installed SDKs and generated code", () => {
    const sources = packageSchemaSources([
      entry("actions.ts", "export function greet(input: Input): Output {}"),
      entry("actions.rbs", "def greet: (Input) -> Output"),
      entry("main.escript", "-spec greet(input()) -> output()."),
      entry("types.mts", "export interface Output {message: string}"),
      entry("modern.f08", "type :: Input"),
      entry(".runinator-sdk/javascript/types.ts", "SDK declarations"),
      entry("runinator_sdk/source.py", "SDK implementation"),
      entry("obj/generated.cs", "generated declarations"),
      entry("node_modules/client/types.ts", "dependency declarations"),
      entry("assets/image.bin", "asset"),
    ]);
    expect(Object.keys(sources)).toEqual([
      "actions.ts",
      "actions.rbs",
      "main.escript",
      "types.mts",
      "modern.f08",
    ]);
  });

  it("keeps an explicit root wire API authoritative", () => {
    expect(
      packageSchemaSources([
        entry("runinator-api.rs", "// explicit public API"),
        entry("src/private.rs", "pub fn unrelated() {}"),
        entry("dependency/runinator-api.rs", "// unrelated API"),
      ]),
    ).toEqual({ "runinator-api.rs": "// explicit public API" });
  });
});
