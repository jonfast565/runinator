use super::*;
use runinator_models::packages::NewPackageVersion;
use runinator_platform::cancellation_token::CancellationToken;

fn request(runtime: &str, text: &str) -> PackageSchemaRequest {
    PackageSchemaRequest {
        manifest: runinator_models::json!({"namespace": "tests", "name": "api", "runtime": {"runtime": runtime, "execution": "host"},
            "exports": [{"name": "answer", "handler": "actions.answer", "input": "stale", "output": "stale"}]}),
        sources: BTreeMap::from([("actions.rs".into(), text.into())]),
    }
}
fn generate(request: &PackageSchemaRequest) -> Json {
    let value = crate::regenerate_package_schema(request, &CancellationToken::new()).unwrap();
    NewPackageVersion::from_manifest(value.clone(), format!("sha256:{}", "0".repeat(64))).unwrap();
    serde_json::to_value(value).unwrap()
}

#[test]
fn every_supported_language_regenerates_source_contracts() {
    for language in runinator_models::foreign_languages::ForeignLanguage::ALL {
        let comment = match language.canonical() {
            "python" | "bash" | "ruby" | "perl" | "powershell" => "#",
            "commonlisp" => ";",
            "cobol" => "*>",
            "fortran" => "!",
            "erlang" => "%",
            "vbnet" => "'",
            "ada" | "haskell" => "--",
            "ocaml" => "(*",
            _ => "//",
        };
        let mut request = request(
            language.canonical(),
            "this code must never execute or parse",
        );
        request.sources.insert("runinator-api.source".into(), format!("{comment} @runinator {{\"name\":\"answer\",\"input\":{{\"count?\":{{\"type\":\"integer\",\"default\":2}}}},\"output\":{{\"value\":\"string\"}}}}"));
        let manifest = generate(&request);
        assert_eq!(
            manifest["exports"][0]["input"][0]["default_value"], 2,
            "{language:?}"
        );
        assert_eq!(
            manifest["provider"]["actions"][0]["results"][0]["type"]["type"],
            "string"
        );
    }
}

#[test]
fn contracts_replace_removed_exports_and_preserve_authentication_and_limits() {
    let mut request = request(
        "node24",
        r#"// @runinator {"name":"answer","input":{"token":{"type":"union","variants":[{"type":"string"},{"type":"null"}]}},"output":{"result":"integer"}}"#,
    );
    request.manifest = runinator_models::json!({"namespace":"tests", "name":"api", "runtime":{"runtime":"node24", "execution":"host"},
        "exports":[{"name":"answer","handler":"actions.answer","limits":{"timeout_ms":1000}}, {"name":"removed","handler":"actions.removed"}],
        "provider":{"name":"packages.tests.api", "metadata":{"credential_scopes":[],"execution_profile":"unsupported"},
        "actions":[{"function_name":"answer","pure":false,"delivery_semantics":"idempotent","credential_scopes":[],"parameters":[{"name":"token","type":{"type":"string"},"required":true,"secret":true}],"results":[]}]}});
    let manifest = generate(&request);
    assert_eq!(manifest["exports"].as_array().unwrap().len(), 1);
    assert_eq!(manifest["exports"][0]["limits"]["timeout_ms"], 1000);
    assert_eq!(
        manifest["provider"]["actions"][0]["delivery_semantics"],
        "idempotent"
    );
    assert_eq!(
        manifest["provider"]["actions"][0]["parameters"][0]["secret"],
        true
    );
    assert_eq!(manifest["exports"][0]["input"][0]["type"]["type"], "union");
}

#[test]
fn missing_invalid_duplicate_and_unterminated_contracts_fail_closed() {
    for source in [
        "old code",
        "// @runinator {}",
        "// @runinator {\"name\":\"answer\",\"input\":[null],\"output\":{}}",
        "// @runinator\n// {}",
        "// @runinator\nexecute()\n// @endruninator",
        "// @runinator {\"name\":\"answer\",\"input\":{},\"output\":{},\"typo\":true}",
        "// @runinator {\"name\":\"answer\",\"input\":{},\"output\":{}}\n// @runinator {\"name\":\"answer\",\"input\":{},\"output\":{}}",
    ] {
        assert!(
            crate::regenerate_package_schema(&request("bash", source), &CancellationToken::new())
                .is_err(),
            "{source}"
        );
    }
    let token = CancellationToken::new();
    token.cancel();
    assert!(
        crate::regenerate_package_schema(&request("rust", "pub fn answer() {}"), &token).is_err()
    );
}

#[test]
fn rust_signatures_records_aliases_serde_and_new_exports_are_passive() {
    let mut request = request(
        "rust1.98.1",
        r#"
        type Enabled = Option<bool>;
        #[serde(rename_all = "camelCase")]
        struct Input { display_name: String, enabled: Enabled, r#type: Option<String>, values: Vec<i64> }
        #[serde(rename_all = "snake_case")]
        enum State { Ready, InProgress, #[serde(skip)] Hidden }
        type Items = Vec<String>;
        struct Output { state: State, items: Items }
        /// Return typed records.
        pub fn answer(input: Input) -> Result<Output, String> { panic!("never execute") }
        /// @runinator-export
        pub fn added(flag: bool) -> Output { panic!("never execute") }
    "#,
    );
    request
        .manifest
        .get_mut("exports")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(runinator_models::json!({"name":"gone", "handler":"actions.gone"}));
    let manifest = generate(&request);
    let answer = manifest["exports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "answer")
        .unwrap();
    assert_eq!(answer["input"][0]["name"], "displayName");
    assert_eq!(answer["input"][1]["required"], false);
    assert!(
        answer["input"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field["name"] == "type")
    );
    assert_eq!(
        answer["output"][1]["type"]["values"],
        json!(["ready", "in_progress"])
    );
    assert_eq!(manifest["exports"].as_array().unwrap().len(), 2);
    assert_eq!(manifest["exports"][0]["handler"], "actions.rs");
}

#[test]
fn rust_rejects_ambiguous_recursive_and_custom_serialization_types() {
    for source in [
        "mod a { pub fn answer(value: String) {} } mod b { pub fn answer(value: String) {} }",
        "struct Input { value: Box<Input> } pub fn answer(input: Input) {}",
        "#[serde(untagged)] enum Output { A(String) } pub fn answer() -> Output { todo!() }",
        "pub fn answer<T>(input: T) {}",
        "pub fn answer(input: Unknown) {}",
        "type String = bool; pub fn answer(input: String) {}",
        "pub fn answer(input: Result<String, String>) {}",
        "struct Input { #[serde(default)] count: i64 } pub fn answer(input: Input) {}",
    ] {
        assert!(
            crate::regenerate_package_schema(&request("rust", source), &CancellationToken::new())
                .is_err(),
            "{source}"
        );
    }
}

#[test]
fn retained_rust_builtins_have_source_owned_contracts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../packages/builtin");
    for name in ["ai-command", "console", "local", "std", "workspace"] {
        let package = root.join(name);
        let request = PackageSchemaRequest {
            manifest: serde_json::from_str(
                &std::fs::read_to_string(package.join("runinator-package.json")).unwrap(),
            )
            .unwrap(),
            sources: BTreeMap::from([
                (
                    "runinator-api.rs".into(),
                    std::fs::read_to_string(package.join("runinator-api.rs")).unwrap(),
                ),
                (
                    "source/invalid.rs".into(),
                    "archive dependency: do not inspect".into(),
                ),
            ]),
        };
        let manifest = generate(&request);
        let original = serde_json::to_value(&request.manifest).unwrap();
        for action in original["provider"]["actions"].as_array().unwrap() {
            let generated = manifest["provider"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|candidate| candidate["function_name"] == action["function_name"])
                .unwrap();
            assert_eq!(generated, action, "{name}: {}", action["function_name"]);
        }
        for export in original["exports"].as_array().unwrap() {
            let generated = manifest["exports"]
                .as_array()
                .unwrap()
                .iter()
                .find(|candidate| candidate["name"] == export["name"])
                .unwrap();
            assert_eq!(generated, export, "{name}: {}", export["name"]);
        }
    }
}

#[test]
fn rust_resolves_records_in_their_module_and_respects_crate_paths() {
    let mut request = request(
        "rust",
        r#"
        struct Output { root: String }
        mod other { pub fn answer() -> bool { true } }
        mod actions {
            struct Output { local: i64 }
            struct ResultFields { nested: Output, root: crate::Output }
            pub fn answer() -> ResultFields { panic!("never execute") }
        }
    "#,
    );
    let text = request.sources.remove("actions.rs").unwrap();
    request.sources.insert("src/lib.rs".into(), text);
    let manifest = generate(&request);
    assert_eq!(
        manifest["exports"][0]["output"][0]["type"]["fields"]["local"]["ty"]["type"],
        "integer"
    );
    assert_eq!(
        manifest["exports"][0]["output"][1]["type"]["fields"]["root"]["ty"]["type"],
        "string"
    );
}
