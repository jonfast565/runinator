import { describe, expect, it } from "vitest";
import { codeSnippetTokens } from "../code-snippet";

describe("API code snippets", () => {
  it.each(["rust", "rexrap"] as const)(
    "preserves all source text and highlights %s",
    (language) => {
      const source =
        language === "rust"
          ? "fn answer(name: String) -> i64 { 42 }"
          : 'node result = packages.demo.answer(name: "Ada", count: 42);';
      const tokens = codeSnippetTokens(source, language);
      expect(tokens.map((token) => token.text).join("")).toBe(source);
      expect(tokens.some((token) => token.className.includes("tok-keyword"))).toBe(true);
      expect(tokens.some((token) => token.className.includes("tok-number"))).toBe(true);
    },
  );
  it("returns text rather than HTML for authored strings", () => {
    const source = 'node result = provider.answer(value: "<script>alert(1)</script>");';
    expect(
      codeSnippetTokens(source, "rexrap")
        .map((token) => token.text)
        .join(""),
    ).toBe(source);
  });
});
