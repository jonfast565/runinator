use runinator_models::foreign_languages::ForeignLanguage;
use std::collections::BTreeMap;

/// Materialize one versioned authoring template without filesystem or service access.
pub fn scaffold(
    language: &str,
    name: &str,
    namespace: &str,
) -> Result<BTreeMap<String, Vec<u8>>, &'static str> {
    runinator_models::packages::validate_package_identifier("name", name)
        .map_err(|_| "invalid package name")?;
    runinator_models::packages::validate_package_namespace("namespace", namespace)
        .map_err(|_| "invalid package namespace")?;
    let normalized = language.trim().to_ascii_lowercase();
    let typescript = normalized == "typescript";
    let family = if typescript {
        ForeignLanguage::JavaScript
    } else {
        ForeignLanguage::parse(&normalized).ok_or("unsupported SDK language")?
    };
    let template_name = if typescript {
        "typescript"
    } else {
        family.canonical()
    };
    let template = super::TEMPLATES
        .iter()
        .find(|(key, _)| *key == template_name)
        .ok_or("missing SDK template")?
        .1;
    let sdk = super::files(family.canonical(), super::SDK_VERSION).ok_or("missing SDK bundle")?;
    let mut files = BTreeMap::new();
    for (path, bytes) in sdk {
        files.insert(path.to_string(), bytes.to_vec());
    }
    for (path, bytes) in template {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| "template is not UTF-8")?
            .replace("__PACKAGE_NAME__", name)
            .replace("__NAMESPACE__", namespace);
        files.insert(path.to_string(), text.into_bytes());
    }
    let (runtime, handler) = match family {
        ForeignLanguage::Python => ("python3.14.7", "actions.greet"),
        ForeignLanguage::JavaScript => ("node22", "actions.greet"),
        ForeignLanguage::Rust => ("rust1.98.1", "greet"),
        ForeignLanguage::Go => ("go", "Greet"),
        ForeignLanguage::CSharp | ForeignLanguage::VbNet => (family.canonical(), "Greet"),
        _ => (family.canonical(), "greet"),
    };
    let manifest = runinator_models::json!({
        "name": name, "namespace": namespace,
        "runtime": {"runtime": runtime, "execution": "host", "sdk": {"version": super::SDK_VERSION}},
        "exports": [{"name": "greet", "handler": handler,
            "input": [{"name": "name", "type": {"type": "string"}, "required": true}],
            "output": [{"name": "message", "type": {"type": "string"}}]}],
        "alias": "latest"
    });
    files.insert(
        "runinator-package.json".into(),
        format!("{manifest}\n").into_bytes(),
    );
    let readme = format!(
        "# {name}\n\nTyped {template_name} package using Runinator SDK {}.\n\n```sh\nruninatorctl packages describe .\nruninatorctl packages prepare .\nruninatorctl packages test . greet --input '{{\"name\":\"Ada\"}}'\nruninatorctl packages publish .\n```\n\nNative SDKs require their language toolchain; C-backed bindings also require json-c and pkg-config. Bash requires jq. Container preparation installs the default image's SDK prerequisites. SDK files are replaced with the trusted version during publication.\n",
        super::SDK_VERSION
    );
    files.insert("README.md".into(), readme.into_bytes());
    Ok(files)
}
