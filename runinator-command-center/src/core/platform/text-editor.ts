export type TextEditorLanguage =
  | "text"
  | "rust"
  | "toml"
  | "yaml"
  | "rexrap"
  | "json"
  | "expression"
  | "python"
  | "javascript"
  | "bash"
  | "commonlisp"
  | "cobol"
  | "c"
  | "cpp"
  | "fortran"
  | "ada"
  | "haskell"
  | "ocaml"
  | "erlang"
  | "ruby"
  | "perl"
  | "php"
  | "go"
  | "swift"
  | "powershell"
  | "csharp"
  | "fsharp"
  | "vbnet";

export type TextEditorDiagnosticSeverity = "error" | "warning" | "info";

export interface TextEditorDiagnostic {
  severity: TextEditorDiagnosticSeverity;
  message: string;
  line: number;
  column: number;
}

export interface TextEditorHostCreateOptions {
  language: TextEditorLanguage;
  value: string;
  readonly?: boolean;
  sourcePath?: string | null;
  onChange(value: string): void;
  onDiagnosticsChange?(diagnostics: TextEditorDiagnostic[]): void;
}

/** Framework-neutral editor surface. CodeMirror implements it in UI/adapters/codemirror/. */
export interface TextEditorHost {
  mount(container: HTMLElement): void;
  destroy(): void;
  getValue(): string;
  setValue(value: string, silent?: boolean): void;
  setReadonly(readonly: boolean): void;
  setLanguage?(language: TextEditorLanguage): void;
  focus(): void;
  goToPosition(line: number, column?: number): void;
  getDiagnostics(): TextEditorDiagnostic[];
  formatDocument?(): Promise<void>;
}

export interface TextEditorHostFactory {
  create(options: TextEditorHostCreateOptions): TextEditorHost;
}
