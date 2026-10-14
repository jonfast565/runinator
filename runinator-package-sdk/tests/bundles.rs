use runinator_models::{foreign_languages::ForeignLanguage, packages::PackageRuntimeSpec};

#[test]
fn all_languages_have_complete_utf8_bundles_and_scaffolds() {
    for language in ForeignLanguage::ALL {
        let files =
            runinator_package_sdk::files(language.canonical(), runinator_package_sdk::SDK_VERSION)
                .unwrap();
        assert!(!files.is_empty(), "{}", language.canonical());
        for (path, bytes) in files {
            assert!(!path.starts_with('/') && !path.split('/').any(|part| part == ".."));
            std::str::from_utf8(bytes).unwrap();
            assert!(!path.contains("/target/") && !path.contains("/node_modules/"));
        }
        let scaffold =
            runinator_package_sdk::scaffold(language.canonical(), "hello", "tests").unwrap();
        assert!(scaffold.contains_key("runinator-package.json"));
        assert!(scaffold.contains_key("README.md"));
        for (path, bytes) in files {
            assert_eq!(scaffold.get(*path).unwrap(), bytes);
        }
    }
    assert!(
        runinator_package_sdk::scaffold("typescript", "hello", "tests")
            .unwrap()
            .contains_key("package-lock.json")
    );
}

#[test]
fn version_selection_preserves_legacy_python_and_requires_opt_in_elsewhere() {
    assert!(
        !runinator_package_sdk::runtime_files(&PackageRuntimeSpec::new("py3.14.7"))
            .unwrap()
            .is_empty()
    );
    assert!(
        runinator_package_sdk::runtime_files(&PackageRuntimeSpec::new("node22"))
            .unwrap()
            .is_empty()
    );
    assert!(runinator_package_sdk::files("go", "999.0.0").is_none());
    assert!(runinator_package_sdk::scaffold("unknown", "hello", "tests").is_err());
    assert!(runinator_package_sdk::scaffold("go", "../bad", "tests").is_err());
}
