//! foreign language runtime defaults.

use super::*;

#[test]
fn configured_runtime_overlays_keep_defaults_and_replace_arrays_and_null() {
    let context = runinator_models::json!({
        "request": 7,
        "config": { "foreign_languages": { "c": {
                "toolchain": { "build_args": ["-O2"] },
                "limits": { "pids": null }
        } } }
    });
    let input = enrich_foreign_code_input(runinator_models::json!({ "language": "gcc" }), &context)
        .unwrap();
    assert_eq!(input["language"], "c");
    assert_eq!(input["context"], context);
    assert_eq!(input["runtime"]["toolchain"]["executable"], "gcc");
    assert_eq!(
        input["runtime"]["toolchain"]["build_args"],
        runinator_models::json!(["-O2"])
    );
    assert_eq!(input["runtime"]["limits"]["memory_mb"], 2048);
    assert!(input["runtime"]["limits"]["pids"].is_null());
}

#[test]
fn gcc_frontend_aliases_have_explicit_runtime_defaults() {
    let cases = [
        ("gcc", "c", "gcc"),
        ("g++", "cpp", "g++"),
        ("gfortran", "fortran", "gfortran"),
        ("gnat", "ada", "gnat"),
    ];

    for (alias, canonical, package) in cases {
        let runtime = ForeignLanguageRuntime::for_language(alias).expect(alias);
        assert_eq!(runtime.canonical, canonical, "{alias}");
        assert_eq!(runtime.image, "debian:bookworm-slim", "{alias}");
        assert!(
            runtime
                .prepare
                .iter()
                .flatten()
                .any(|argument| argument.contains(package)),
            "{alias}"
        );
    }
}

#[test]
fn haskell_aliases_have_explicit_runtime_defaults() {
    for alias in ["haskell", "hs", "ghc"] {
        let runtime = ForeignLanguageRuntime::for_language(alias).expect(alias);
        assert_eq!(runtime.canonical, "haskell", "{alias}");
        assert_eq!(runtime.image, "debian:bookworm-slim", "{alias}");
        assert!(
            runtime
                .prepare
                .iter()
                .flatten()
                .any(|argument| argument.contains("libghc-aeson-dev")),
            "{alias}"
        );
    }
}

#[test]
fn ocaml_and_erlang_aliases_have_explicit_runtime_defaults() {
    let cases = [
        ("ocaml", "ocaml", "ocaml-findlib"),
        ("ml", "ocaml", "libyojson-ocaml-dev"),
        ("ocamlopt", "ocaml", "ocaml"),
        ("erlang", "erlang", "erlang-nox"),
        ("erl", "erlang", "erlang-jiffy"),
        ("escript", "erlang", "erlang-nox"),
    ];

    for (alias, canonical, package) in cases {
        let runtime = ForeignLanguageRuntime::for_language(alias).expect(alias);
        assert_eq!(runtime.canonical, canonical, "{alias}");
        assert_eq!(runtime.image, "debian:bookworm-slim", "{alias}");
        assert!(
            runtime
                .prepare
                .iter()
                .flatten()
                .any(|argument| argument.contains(package)),
            "{alias}"
        );
    }
}
