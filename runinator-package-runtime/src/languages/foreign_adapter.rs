use super::RuntimeAdapter;
use runinator_models::{
    foreign_language_runtime::ForeignLanguageRuntime, foreign_languages::ForeignLanguage,
};
use runinator_platform::errors::SendableError;
use std::{
    fs,
    path::{Component, Path},
};

pub(super) struct ForeignAdapter(ForeignLanguage);

static ADAPTERS: [ForeignAdapter; 22] = [
    ForeignAdapter(ForeignLanguage::Python),
    ForeignAdapter(ForeignLanguage::JavaScript),
    ForeignAdapter(ForeignLanguage::Bash),
    ForeignAdapter(ForeignLanguage::CommonLisp),
    ForeignAdapter(ForeignLanguage::Cobol),
    ForeignAdapter(ForeignLanguage::C),
    ForeignAdapter(ForeignLanguage::Cpp),
    ForeignAdapter(ForeignLanguage::Fortran),
    ForeignAdapter(ForeignLanguage::Ada),
    ForeignAdapter(ForeignLanguage::Haskell),
    ForeignAdapter(ForeignLanguage::Ocaml),
    ForeignAdapter(ForeignLanguage::Erlang),
    ForeignAdapter(ForeignLanguage::Ruby),
    ForeignAdapter(ForeignLanguage::Perl),
    ForeignAdapter(ForeignLanguage::Php),
    ForeignAdapter(ForeignLanguage::Go),
    ForeignAdapter(ForeignLanguage::Swift),
    ForeignAdapter(ForeignLanguage::PowerShell),
    ForeignAdapter(ForeignLanguage::CSharp),
    ForeignAdapter(ForeignLanguage::FSharp),
    ForeignAdapter(ForeignLanguage::VbNet),
    ForeignAdapter(ForeignLanguage::Rust),
];

pub(super) fn resolve(name: &str) -> Option<&'static dyn RuntimeAdapter> {
    let language = ForeignLanguage::parse(name)?;
    ADAPTERS
        .iter()
        .find(|adapter| adapter.0 == language)
        .map(|adapter| adapter as &dyn RuntimeAdapter)
}

impl RuntimeAdapter for ForeignAdapter {
    fn preparation_identity(&self) -> Vec<u8> {
        let adapter = crate::foreign_languages::adapter_for(self.family())
            .expect("registered foreign language");
        serde_json::to_vec(&(
            adapter.source_filename(),
            adapter.runner_filename(),
            adapter.runner_source(),
            adapter.additional_files(),
        ))
        .expect("static foreign helper identity serializes")
    }
    fn family(&self) -> &'static str {
        self.0.canonical()
    }
    fn default_image(&self, _: &str) -> String {
        ForeignLanguageRuntime::for_language(self.family())
            .expect("registered language has a runtime")
            .image
            .into()
    }
    fn shim_filename(&self) -> &'static str {
        "runinator_dispatch.sh"
    }
    fn shim_source(&self) -> &'static str {
        "set -eu\n"
    }
    fn stage(
        &self,
        package: &Path,
        handler: &str,
        directory: &Path,
        execution_directory: &str,
    ) -> Result<(), SendableError> {
        let adapter = crate::foreign_languages::adapter_for(self.family())?;
        let relative = Path::new(handler);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(crate::errors::INVALID_REQUEST
                .error("foreign handler must be a relative source path"));
        }
        let source = fs::canonicalize(package.join(relative)).map_err(unreadable)?;
        let root = fs::canonicalize(package).map_err(unreadable)?;
        if !source.starts_with(root) {
            return Err(crate::errors::INVALID_REQUEST.error("handler escapes package"));
        }
        fs::copy(source, directory.join(adapter.source_filename())).map_err(unreadable)?;
        let rewrite = |text: &str| text.replace("/work", execution_directory);
        if !adapter.runner_filename().is_empty() {
            fs::write(
                directory.join(adapter.runner_filename()),
                rewrite(adapter.runner_source()),
            )
            .map_err(unreadable)?;
        }
        for (name, content) in adapter.additional_files() {
            fs::write(directory.join(name), rewrite(content)).map_err(unreadable)?;
        }
        Ok(())
    }
    fn preparation(&self, adapter: &str, environment: &str) -> Vec<Vec<String>> {
        let source = |name: &str| format!("{adapter}/{name}");
        let binary = format!(
            "{environment}/foreign{}",
            (if environment.starts_with("/environment") {
                ""
            } else {
                std::env::consts::EXE_SUFFIX
            })
        );
        let args: Vec<String> = match self.0 {
            ForeignLanguage::C => vec![
                "gcc".into(),
                "-std=c17".into(),
                "-O2".into(),
                "-Wall".into(),
                "-Wextra".into(),
                "-Wpedantic".into(),
                source("foreign.c"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Cpp => vec![
                "g++".into(),
                "-std=c++20".into(),
                "-O2".into(),
                "-Wall".into(),
                "-Wextra".into(),
                "-Wpedantic".into(),
                source("foreign.cpp"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Cobol => vec![
                "cobc".into(),
                "-x".into(),
                "-free".into(),
                "-Wall".into(),
                source("foreign.cob"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Fortran => vec![
                "gfortran".into(),
                "-std=f2018".into(),
                "-O2".into(),
                "-Wall".into(),
                "-Wextra".into(),
                "-pedantic".into(),
                source("foreign.f90"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Ada => vec![
                "gnatmake".into(),
                "-q".into(),
                "-gnat2022".into(),
                "-O2".into(),
                "-gnatwa".into(),
                source("runinator_foreign.adb"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Haskell => vec![
                "ghc".into(),
                "-O2".into(),
                "-Wall".into(),
                "-outputdir".into(),
                format!("{environment}/build"),
                format!("-i{adapter}"),
                source("Main.hs"),
                source("Foreign.hs"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Ocaml => vec![
                "ocamlfind".into(),
                "ocamlopt".into(),
                "-package".into(),
                "yojson".into(),
                "-linkpkg".into(),
                source("foreign.ml"),
                source("runinator_main.ml"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Erlang => vec![
                "erlc".into(),
                "-o".into(),
                adapter.into(),
                source("foreign.erl"),
            ],
            ForeignLanguage::Go => vec![
                "go".into(),
                "build".into(),
                "-o".into(),
                binary,
                source("runinator_runner.go"),
                source("foreign.go"),
            ],
            ForeignLanguage::Swift => vec![
                "swiftc".into(),
                "-module-cache-path".into(),
                format!("{environment}/module-cache"),
                source("foreign.swift"),
                source("main.swift"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::Rust => vec![
                "rustc".into(),
                "--edition=2024".into(),
                source("foreign.rs"),
                "-o".into(),
                binary,
            ],
            ForeignLanguage::CSharp | ForeignLanguage::FSharp | ForeignLanguage::VbNet => {
                let extension = match self.0 {
                    ForeignLanguage::CSharp => "csproj",
                    ForeignLanguage::FSharp => "fsproj",
                    _ => "vbproj",
                };
                vec![
                    "dotnet".into(),
                    "build".into(),
                    source(&format!("runinator.{extension}")),
                    "--configuration".into(),
                    "Release".into(),
                    "--output".into(),
                    format!("{environment}/bin"),
                    format!("-p:BaseIntermediateOutputPath={environment}/obj/"),
                ]
            }
            _ => return Vec::new(),
        };
        vec![args]
    }
    fn prepared_command(&self, adapter: &str, environment: &str) -> Vec<String> {
        match self.0 {
            ForeignLanguage::C
            | ForeignLanguage::Cpp
            | ForeignLanguage::Cobol
            | ForeignLanguage::Fortran
            | ForeignLanguage::Ada
            | ForeignLanguage::Rust => vec![
                "sh".into(),
                "-c".into(),
                format!(
                    "exec {} < \"$RUNINATOR_CONTEXT\" > \"$RUNINATOR_OUTPUT\"",
                    shell_quote(&format!(
                        "{environment}/foreign{}",
                        (if environment.starts_with("/environment") {
                            ""
                        } else {
                            std::env::consts::EXE_SUFFIX
                        })
                    ))
                ),
            ],
            ForeignLanguage::Haskell
            | ForeignLanguage::Ocaml
            | ForeignLanguage::Go
            | ForeignLanguage::Swift => vec![format!(
                "{environment}/foreign{}",
                (if environment.starts_with("/environment") {
                    ""
                } else {
                    std::env::consts::EXE_SUFFIX
                })
            )],
            ForeignLanguage::CSharp | ForeignLanguage::FSharp | ForeignLanguage::VbNet => {
                vec!["dotnet".into(), format!("{environment}/bin/runinator.dll")]
            }
            _ => {
                let language = crate::foreign_languages::adapter_for(self.family())
                    .expect("registered foreign language");
                let file = format!("{adapter}/{}", language.runner_filename());
                let mut command: Vec<String> = match self.0 {
                    ForeignLanguage::CommonLisp => {
                        ["sbcl", "--noinform", "--disable-debugger", "--script"]
                            .iter()
                            .map(|value| value.to_string())
                            .collect()
                    }
                    ForeignLanguage::PowerShell => {
                        ["pwsh", "-NoLogo", "-NoProfile", "-NonInteractive", "-File"]
                            .iter()
                            .map(|value| value.to_string())
                            .collect()
                    }
                    _ => vec![language.default_executable().into()],
                };
                command.push(file);
                command
            }
        }
    }
    fn command(&self, runtime_dir: &str) -> Vec<String> {
        vec![
            "sh".into(),
            format!("{runtime_dir}/{}", self.shim_filename()),
        ]
    }
}

fn unreadable(error: std::io::Error) -> SendableError {
    crate::errors::PACKAGE_UNREADABLE.error(error.to_string())
}
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
