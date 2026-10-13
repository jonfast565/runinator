import { syntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import {
  canonicalForeignLanguage,
  codeEditorLanguage,
  loadForeignLanguageExtension,
} from "../foreign-language";

describe("foreign do language highlighting", () => {
  it.each([
    ["py", "python"],
    ["node", "javascript"],
    ["sh", "bash"],
    ["common-lisp", "commonlisp"],
    ["sbcl", "commonlisp"],
    ["gnucobol", "cobol"],
    ["gcc", "c"],
    ["g++", "cpp"],
    ["gfortran", "fortran"],
    ["gnat", "ada"],
    ["hs", "haskell"],
    ["ghc", "haskell"],
    ["ocamlopt", "ocaml"],
    ["ml", "ocaml"],
    ["escript", "erlang"],
    ["erl", "erlang"],
    ["golang", "go"],
    ["pwsh", "powershell"],
    ["c#", "csharp"],
    ["f#", "fsharp"],
    ["vb.net", "vbnet"],
  ])("canonicalizes %s to %s", (input, expected) => {
    expect(canonicalForeignLanguage(input)).toBe(expected);
  });

  it.each([
    "rust",
    "toml",
    "yaml",
    "python",
    "javascript",
    "bash",
    "commonlisp",
    "cobol",
    "c",
    "cpp",
    "fortran",
    "ada",
    "haskell",
    "ocaml",
    "erlang",
    "ruby",
    "perl",
    "php",
    "go",
    "swift",
    "powershell",
    "csharp",
    "fsharp",
    "vbnet",
  ] as const)("installs the %s parser", async (language) => {
    const source = language === "php" ? "<?php function main($context) { return 1; }" : "main";
    const extension = await loadForeignLanguageExtension(language);
    const state = EditorState.create({
      doc: source,
      extensions: [extension],
    });

    const tree = syntaxTree(state);
    expect(tree.length).toBeGreaterThan(0);
    expect(tree.topNode.type.isError).toBe(false);
  });

  it("uses JSON and plain text editors for manifest and lock files", () => {
    expect(codeEditorLanguage("json")).toBe("json");
    expect(codeEditorLanguage("text")).toBe("text");
    expect(codeEditorLanguage("unknown")).toBe("text");
  });
});
