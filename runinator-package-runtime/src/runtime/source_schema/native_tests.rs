//! Native source signatures reach the canonical export/provider projection without an SDK opt-in.

use runinator_models::packages::{NewPackageVersion, PackageSchemaRequest};
use runinator_platform::cancellation_token::CancellationToken;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn request(runtime: &str, path: &str, source: &str) -> PackageSchemaRequest {
    PackageSchemaRequest {
        manifest: runinator_models::json!({"namespace":"tests", "name":"native", "runtime":{"runtime":runtime, "execution":"host"},
            "exports":[{"name":"greet", "handler":"greet", "input":[], "output":[], "limits":{"timeout_ms":1234}}],
            "provider":{"name":"packages.tests.native", "metadata":{"credential_scopes":[],"execution_profile":"unsupported"},
                "actions":[{"function_name":"greet","pure":false,"delivery_semantics":"idempotent","credential_scopes":[],
                    "parameters":[{"name":"name","type":{"type":"string"},"required":true,"secret":true}],"results":[]}]}}),
        sources: BTreeMap::from([(path.into(), source.into())]),
    }
}

fn generate(request: &PackageSchemaRequest) -> Value {
    let manifest = crate::regenerate_package_schema(request, &CancellationToken::new()).unwrap();
    NewPackageVersion::from_manifest(manifest.clone(), format!("sha256:{}", "0".repeat(64)))
        .unwrap();
    serde_json::to_value(manifest).unwrap()
}

#[test]
fn typed_languages_regenerate_without_manual_schema_comments() {
    let fixtures = [
        (
            "node22",
            "actions.ts",
            "interface Input {name: string;} interface Output {message: string;} export function greet(input: Input): Output {throw new Error('never execute');}",
        ),
        (
            "go",
            "main.go",
            "package main\ntype Input struct { Name string `json:\"name\"` }\ntype Output struct { Message string `json:\"message\"` }\nfunc greet(input Input) Output { panic(\"never execute\") }",
        ),
        (
            "swift",
            "main.swift",
            "struct Input: Codable { let name: String }\nstruct Output: Codable { let message: String }\nfunc greet(input: Input) -> Output { fatalError() }",
        ),
        (
            "csharp",
            "Main.cs",
            "public record Input(string Name); public record Output(string Message); public static Output greet(Input input) {throw new Exception();}",
        ),
        (
            "fsharp",
            "Main.fs",
            "type Input = {name: string}\ntype Output = {message: string}\nlet greet (input: Input) : Output = failwith \"never execute\"",
        ),
        (
            "vbnet",
            "Main.vb",
            "Public Class Input\nPublic Property Name As String\nEnd Class\nPublic Class Output\nPublic Property Message As String\nEnd Class\nPublic Function greet(input As Input) As Output\nThrow New Exception()\nEnd Function",
        ),
        (
            "c",
            "main.c",
            "struct Input {char* name;}; struct Output {char* message;}; struct Output greet(struct Input input) { abort(); }",
        ),
        (
            "cpp",
            "main.cpp",
            "struct Input {std::string name;}; struct Output {std::string message;}; Output greet(Input input) {throw 1;}",
        ),
        (
            "haskell",
            "Main.hs",
            "data Input = Input {name :: Text}\ndata Output = Output {message :: Text}\ngreet :: Input -> IO Output\ngreet input = error \"never execute\"",
        ),
        (
            "ocaml",
            "main.ml",
            "type input = {name: string}\ntype output = {message: string}\nlet greet (arg: input) : output = failwith \"never execute\"",
        ),
        (
            "erlang",
            "main.escript",
            "-type input() :: #{<<\"name\">> := binary()}.\n-type output() :: #{<<\"message\">> := binary()}.\n-spec greet(input()) -> output().\ngreet(Input) -> error(never_execute).",
        ),
        (
            "ruby",
            "actions.rbs",
            "type input = {name: String}\ntype output = {message: String}\nclass Actions\n def greet: (input) -> output\nend",
        ),
        (
            "php",
            "actions.php",
            "<?php class Input {public string $name;} class Output {public string $message;} function greet(Input $input): Output {throw new Exception();}",
        ),
        (
            "powershell",
            "main.ps1",
            "class Input {\n[string] $name\n}\nclass Output {\n[string] $message\n}\n[OutputType([Output])] function greet {param([Input] $input) throw 'never execute'}",
        ),
        (
            "ada",
            "main.adb",
            "subtype Text is String(1..80);\ntype Input is record name: Text; end record;\ntype Output is record message: Text; end record;\nfunction greet(arg: Input) return Output is begin raise Program_Error; end;",
        ),
        (
            "fortran",
            "main.f90",
            "type :: Input\ncharacter(80) :: name\nend type\ntype :: Output\ncharacter(80) :: message\nend type\nfunction greet(arg) result(res)\ntype(Input), intent(in) :: arg\ntype(Output) :: res\nerror stop\nend function",
        ),
        (
            "commonlisp",
            "main.lisp",
            "(defstruct input (name \"\" :type string))\n(defstruct output (message \"\" :type string))\n(declaim (ftype (function (input) output) greet))\n(defun greet (input) (error \"never execute\"))",
        ),
        (
            "cobol",
            "main.cob",
            "identification division.\nprogram-id. greet.\ndata division.\nlinkage section.\n01 input-record.\n 05 name pic x(80).\n01 output-record.\n 05 greeting pic x(80).\nprocedure division using input-record returning output-record.\nstop run.\nend program greet.",
        ),
    ];
    for (runtime, path, source) in fixtures {
        let manifest = generate(&request(runtime, path, source));
        assert_eq!(
            manifest["exports"][0]["input"][0]["name"], "name",
            "{runtime}"
        );
        assert_eq!(
            manifest["exports"][0]["input"][0]["type"]["type"], "string",
            "{runtime}"
        );
        assert_eq!(
            manifest["exports"][0]["output"][0]["type"]["type"], "string",
            "{runtime}"
        );
        assert_eq!(
            manifest["exports"][0]["input"], manifest["provider"]["actions"][0]["parameters"],
            "{runtime}"
        );
        assert_eq!(
            manifest["exports"][0]["output"], manifest["provider"]["actions"][0]["results"],
            "{runtime}"
        );
        assert_eq!(manifest["exports"][0]["limits"]["timeout_ms"], 1234);
        assert_eq!(
            manifest["provider"]["actions"][0]["delivery_semantics"],
            "idempotent"
        );
        assert_eq!(
            manifest["provider"]["actions"][0]["parameters"][0]["secret"],
            true
        );
    }
}

#[test]
fn explicit_wire_contracts_override_custom_codecs_and_typed_roots_are_scoped() {
    let mut custom = request(
        "node22",
        "actions.ts",
        "export function greet(input: Custom): Unknown { throw 1; }",
    );
    custom.sources.get_mut("actions.ts").unwrap().push_str("\n// @runinator {\"name\":\"greet\",\"input\":{\"name\":\"string\"},\"output\":{\"message\":\"string\"}}");
    assert_eq!(
        generate(&custom)["exports"][0]["output"][0]["name"],
        "message"
    );

    let mut scoped = request(
        "go",
        "runinator-api.go",
        "package main\nfunc greet(name string) int { panic(\"never execute\") }",
    );
    scoped.sources.insert(
        "vendor/other.go".into(),
        "func greet(unknown Unresolved) Unresolved {}".into(),
    );
    assert_eq!(
        generate(&scoped)["exports"][0]["output"],
        json!([{"name":"result", "type":{"type":"integer"}}])
    );
}

#[test]
fn schema_changes_and_unsupported_types_never_retain_stale_fields() {
    let mut input = request(
        "node22",
        "actions.ts",
        "export function greet(name: string): number {throw 1;}",
    );
    let initial = generate(&input);
    input.manifest = serde_json::from_value(initial).unwrap();
    input.sources.insert(
        "actions.ts".into(),
        "export function greet(name: boolean): string {throw 1;}".into(),
    );
    let updated = generate(&input);
    assert_eq!(updated["exports"][0]["input"][0]["type"]["type"], "boolean");
    assert_eq!(
        updated["provider"]["actions"][0]["results"][0]["type"]["type"],
        "string"
    );
    input.sources.insert(
        "actions.ts".into(),
        "export function greet(name: Unknown): string {throw 1;}".into(),
    );
    assert!(crate::regenerate_package_schema(&input, &CancellationToken::new()).is_err());
}
