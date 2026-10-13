import { EditorState } from "@codemirror/state";
import { ensureSyntaxTree, StreamLanguage } from "@codemirror/language";
import { classHighlighter, highlightTree } from "@lezer/highlight";
import { rust } from "@codemirror/legacy-modes/mode/rust";
import { rexrapParser } from "./rexrap-tokenizer";

export interface CodeToken {
  text: string;
  className: string;
}
const rustLanguage = StreamLanguage.define(rust);

export function codeSnippetTokens(source: string, language: "rust" | "rexrap"): CodeToken[] {
  const state = EditorState.create({
    doc: source,
    extensions: [language === "rust" ? rustLanguage : rexrapParser],
  });
  const tree = ensureSyntaxTree(state, source.length, 100);
  const tokens: CodeToken[] = [];
  let position = 0;

  if (tree) {
    highlightTree(tree, classHighlighter, (from, to, className) => {
      if (from > position) {
        tokens.push({ text: source.slice(position, from), className: "" });
      }

      tokens.push({ text: source.slice(from, to), className });
      position = to;
    });
  }

  if (position < source.length) {
    tokens.push({ text: source.slice(position), className: "" });
  }

  return tokens;
}
