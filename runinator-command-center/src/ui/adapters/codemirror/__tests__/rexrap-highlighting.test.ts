import { StringStream } from "@codemirror/language";
import { describe, expect, it } from "vitest";
import { rexrapStreamParser } from "../rexrap-tokenizer";
import {
  ATOMS,
  BUILTINS,
  CONTROL_KW,
  DECL_KW,
  IMPORT_KINDS,
  MODIFIER_KW,
  OP_KW,
  OUTCOMES,
} from "../rexrap-vocabulary";

// the pest grammar owns the language's fixed words; both highlighters are checked against it.
const grammar = Object.values(
  import.meta.glob<string>("../../../../../../runinator-rexrap-syntax/src/rexrap.pest", {
    eager: true,
    query: "?raw",
    import: "default",
  }),
)[0];
const textMate = JSON.parse(
  Object.values(
    import.meta.glob<string>(
      "../../../../../../runinator-lsp/editors/vscode/syntaxes/wdl.tmLanguage.json",
      { eager: true, query: "?raw", import: "default" },
    ),
  )[0],
) as { repository: Record<string, { match?: string } | undefined> };

// grammar literals that are lexical pieces rather than words: duration units, the version prefix,
// and the identifier underscore.
const NON_KEYWORD_LITERALS = new Set(["s", "m", "h", "d", "v", "_"]);

// quoted word literals of the grammar outside `//` comments, mirroring the syntax crate's build.rs.
function grammarWords(source: string): Set<string> {
  const words = new Set<string>();

  for (const line of source.split("\n")) {
    for (const match of line.matchAll(/"((?:[^"\\]|\\.)*)"|\/\//g)) {
      if (match[0] === "//") {
        break;
      }

      if (/^[A-Za-z0-9_]+$/.test(match[1])) {
        words.add(match[1]);
      }
    }
  }

  return words;
}

function textMateWords(key: string): Set<string> {
  const match = textMate.repository[key]?.match ?? "";
  const alternation = /\\b\(\?:([A-Za-z0-9_|]+)\)\\b/.exec(match);
  return new Set(alternation ? alternation[1].split("|") : []);
}

function tokenize(source: string): [string, string | null][] {
  const state = rexrapStreamParser.startState!(2);
  const tokens: [string, string | null][] = [];

  for (const line of source.split("\n")) {
    const stream = new StringStream(line, 4, 2);

    while (!stream.eol()) {
      const style = rexrapStreamParser.token(stream, state);
      const text = stream.current();

      if (text.trim()) {
        tokens.push([text, style]);
      }

      stream.start = stream.pos;
    }
  }

  return tokens;
}

describe("rexrap highlighting vocabulary", () => {
  it("colors every word the grammar spells", () => {
    const highlighted = new Set([
      ...DECL_KW,
      ...CONTROL_KW,
      ...MODIFIER_KW,
      ...OP_KW,
      ...OUTCOMES,
      ...ATOMS,
      ...BUILTINS,
      "true",
      "false",
      "null",
    ]);
    const missing = [...grammarWords(grammar)].filter(
      (word) => !highlighted.has(word) && !NON_KEYWORD_LITERALS.has(word),
    );

    expect(missing).toEqual([]);
  });

  it.each([
    ["declaration-keywords", DECL_KW],
    ["control-keywords", CONTROL_KW],
    ["modifier-keywords", MODIFIER_KW],
    ["operator-keywords", OP_KW],
    ["outcomes", OUTCOMES],
    ["atoms", ATOMS],
    ["builtins", BUILTINS],
  ])("keeps the VS Code %s group in sync", (key, words) => {
    expect([...textMateWords(key)].sort()).toEqual([...words].sort());
  });

  it("lists every import kind in the VS Code import pattern", () => {
    const pattern = JSON.stringify(textMate.repository["path-declarations"]);

    expect(pattern).toContain(`(${[...IMPORT_KINDS].sort().join("|")})`);
  });
});

describe("rexrap tokenizer", () => {
  it("highlights an import kind and its package path", () => {
    expect(tokenize("import packages demo.image_tools as images")).toEqual([
      ["import", "declKw"],
      ["packages", "declKw"],
      ["demo.image_tools", "provider"],
      ["as", "modifierKw"],
      ["images", "variableName"],
    ]);
  });

  it("keeps hyphenated and kindless import paths whole", () => {
    expect(tokenize("import acme-tools.helpers @revision(2)")).toEqual([
      ["import", "declKw"],
      ["acme-tools.helpers", "provider"],
      ["@revision", "annotation"],
      ["(", "bracket"],
      ["2", "number"],
      [")", "bracket"],
    ]);
  });

  it("highlights the latest revision selector as an atom", () => {
    expect(
      tokenize("import workflow acme.billing.reconcile @revision(latest) as reconcile"),
    ).toEqual([
      ["import", "declKw"],
      ["workflow", "declKw"],
      ["acme.billing.reconcile", "provider"],
      ["@revision", "annotation"],
      ["(", "bracket"],
      ["latest", "atom"],
      [")", "bracket"],
      ["as", "modifierKw"],
      ["reconcile", "variableName"],
    ]);
  });

  it("treats a lone kind word as the import path", () => {
    expect(tokenize("import settings")).toEqual([
      ["import", "declKw"],
      ["settings", "declKw"],
    ]);
  });

  it("highlights container blocks and the version header", () => {
    const tokens = tokenize("language rexrap-1\npackage {\n}\ntests {\n}\nsettings {\n}");

    expect(tokens.slice(0, 2)).toEqual([
      ["language", "declKw"],
      ["rexrap-1", "atom"],
    ]);
    expect(tokens.filter(([, style]) => style === "declKw").map(([text]) => text)).toEqual([
      "language",
      "package",
      "tests",
      "settings",
    ]);
  });

  it("highlights namespace, module, and key paths only where they declare", () => {
    expect(tokenize("namespace runinator.missions {")[1]).toEqual([
      "runinator.missions",
      "provider",
    ]);
    expect(tokenize("key runinator.missions.prepare")[1]).toEqual([
      "runinator.missions.prepare",
      "provider",
    ]);
    expect(tokenize('signal "go" key params.id')).toContainEqual(["params", "refRoot"]);
  });

  it("highlights notify and concurrency policy words", () => {
    expect(
      tokenize('notify on retry_exhausted -> app "x" severity critical after 5m interactive'),
    ).toEqual([
      ["notify", "declKw"],
      ["on", "controlKw"],
      ["retry_exhausted", "atom"],
      ["->", "arrow"],
      ["app", "atom"],
      ['"x"', "string"],
      ["severity", "modifierKw"],
      ["critical", "atom"],
      ["after", "modifierKw"],
      ["5m", "number"],
      ["interactive", "modifierKw"],
    ]);
    expect(tokenize("concurrency 1 cancel_previous")[2]).toEqual(["cancel_previous", "atom"]);
  });
});
