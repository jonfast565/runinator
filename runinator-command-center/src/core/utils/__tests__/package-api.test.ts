import { describe, expect, it } from "vitest";
import type { ActionMetadata, PackageCatalogEntry } from "../../domain/models";
import { apiType, callableExample, callableSignature } from "../package-api";

const action: ActionMetadata = {
  function_name: "request",
  credential_scopes: [],
  parameters: [
    { name: "url", type: { type: "string" }, required: true, secret: false },
    {
      name: "redirects",
      type: { type: "boolean" },
      required: false,
      secret: false,
      default_value: false,
    },
  ],
  results: [{ name: "response", type: { type: "any" } }],
};
const entry = {
  namespace: "runinator.builtin",
  package_name: "http",
  version: 7,
} as PackageCatalogEntry;

describe("package API references", () => {
  it("keeps nested, optional and open record fields visible in array types", () => {
    const text = apiType({
      type: "array",
      items: {
        type: "struct",
        fields: {
          status: {
            required: false,
            ty: {
              type: "struct",
              fields: { name: { required: true, ty: { type: "string" } } },
            },
          },
        },
        additional: { type: "any" },
      },
    });
    expect(text).toContain("status?: { name: string }");
    expect(text).toContain("[key: string]: any");
    expect(text).toMatch(/^array</);
  });
  it("shows optional arguments and false defaults, with result field names", () => {
    const signature = callableSignature(action);
    expect(signature).toContain("url: string");
    expect(signature).toContain("redirects?: boolean = false");
    expect(signature).toContain("response: any");
    expect(callableSignature({ ...action, parameters: [], results: [] })).toBe(
      "fn request() -> ()",
    );
  });
  it("pins workflow examples to the viewed release and supplies only required arguments", () => {
    const example = callableExample(action, entry);
    expect(example).toContain("import packages runinator.builtin.http @revision(7) as api");
    expect(example).toContain("api.request(\n    url: params.url,");
    expect(example).not.toContain("redirects:");
  });
});
