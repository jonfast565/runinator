//! covers runtime-string resolution, since a manifest's `runtime` is the one thing here that is
//! author-supplied and has to survive versions this build has never seen.

use super::*;

#[test]
fn resolves_a_family_and_carries_its_version_through() {
    let (adapter, version) = adapter_for("python3.13").unwrap();
    assert_eq!(adapter.family(), "python");
    assert_eq!(version, "3.13");
    assert_eq!(adapter.default_image(&version), "python:3.13-slim");

    let (adapter, version) = adapter_for("node22").unwrap();
    assert_eq!(adapter.family(), "node");
    assert_eq!(adapter.default_image(&version), "node:22-slim");
}

#[test]
fn a_bare_family_selects_the_managed_default_version() {
    let (adapter, version) = adapter_for("python").unwrap();
    assert!(version.is_empty());
    assert_eq!(adapter.default_image(&version), "python:3.14.7-slim");
}

#[test]
fn an_unknown_version_still_resolves_to_an_image() {
    // the version is carried through rather than matched against a list, so a package naming a
    // version newer than this build still runs instead of failing on our ignorance of it.
    let (adapter, version) = adapter_for("python3.99").unwrap();
    assert_eq!(adapter.default_image(&version), "python:3.99-slim");
}

#[test]
fn an_unsupported_runtime_is_refused_by_name() {
    let error = match adapter_for("notalanguage99") {
        Ok(_) => panic!("unknown runtime should not resolve"),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("FUNC002"));
    assert!(error.contains("notalanguage"));
}

#[test]
fn aliases_resolve_to_the_same_adapter() {
    for alias in ["py3.13", "python3.13", "PYTHON3.13"] {
        assert_eq!(adapter_for(alias).unwrap().0.family(), "python");
    }
    for alias in ["js", "javascript", "nodejs20"] {
        assert_eq!(adapter_for(alias).unwrap().0.family(), "node");
    }
}

#[test]
fn every_supported_language_has_one_staging_and_prepared_execution_contract() {
    for language in runinator_models::foreign_languages::ForeignLanguage::ALL {
        let adapter = foreign_code_adapter(language.canonical()).unwrap();
        assert_eq!(adapter.family(), language.canonical());
        let preparation = adapter.preparation("/environment/adapter", "/environment");
        assert!(preparation.iter().all(|command| !command.is_empty()
            && command.iter().all(|argument| !argument.contains('\0'))));
        let command = adapter.prepared_command("/environment/adapter", "/environment");
        assert!(!command.is_empty());
        assert!(
            !command
                .iter()
                .any(|argument| argument.contains("/tmp/runinator_foreign")
                    || argument.contains("dotnet run")
                    || argument.contains("go run"))
        );
        let source = crate::foreign_languages::adapter_for(language.canonical()).unwrap();
        assert!(!source.source_filename().is_empty());
        let identity = String::from_utf8(adapter.preparation_identity()).unwrap();
        assert!(identity.contains(source.source_filename()));
        for (name, _) in source.additional_files() {
            assert!(identity.contains(name));
        }
        assert!(
            !source.runner_source().contains("compile:file")
                && !source.runner_source().contains("gcc ")
                && !source.runner_source().contains("rustc ")
        );
    }
}
