use super::RuntimeAdapter;
use runinator_models::foreign_languages::ForeignLanguage;
use runinator_platform::errors::SendableError;
use std::{fs, path::Path};

/// Project preparation for SDK packages; inline foreign code retains its own ABI.
pub(super) struct SdkAdapter(ForeignLanguage);

static ADAPTERS: [SdkAdapter; 21] = [
    SdkAdapter(ForeignLanguage::JavaScript),
    SdkAdapter(ForeignLanguage::Bash),
    SdkAdapter(ForeignLanguage::CommonLisp),
    SdkAdapter(ForeignLanguage::Cobol),
    SdkAdapter(ForeignLanguage::C),
    SdkAdapter(ForeignLanguage::Cpp),
    SdkAdapter(ForeignLanguage::Fortran),
    SdkAdapter(ForeignLanguage::Ada),
    SdkAdapter(ForeignLanguage::Haskell),
    SdkAdapter(ForeignLanguage::Ocaml),
    SdkAdapter(ForeignLanguage::Erlang),
    SdkAdapter(ForeignLanguage::Go),
    SdkAdapter(ForeignLanguage::Rust),
    SdkAdapter(ForeignLanguage::Ruby),
    SdkAdapter(ForeignLanguage::Perl),
    SdkAdapter(ForeignLanguage::Php),
    SdkAdapter(ForeignLanguage::Swift),
    SdkAdapter(ForeignLanguage::PowerShell),
    SdkAdapter(ForeignLanguage::CSharp),
    SdkAdapter(ForeignLanguage::FSharp),
    SdkAdapter(ForeignLanguage::VbNet),
];

pub(super) fn resolve(
    runtime: &runinator_models::packages::PackageRuntimeSpec,
) -> Result<Option<&'static dyn RuntimeAdapter>, SendableError> {
    if runtime.sdk.is_none() {
        return Ok(None);
    }
    runinator_package_sdk::runtime_files(runtime)
        .map_err(|error| crate::errors::INVALID_REQUEST.error(error))?;
    let name = runtime.runtime.trim().to_ascii_lowercase();
    let prefix = name
        .split(|c: char| c.is_ascii_digit())
        .next()
        .unwrap_or("")
        .trim_end_matches('-');
    let language = ForeignLanguage::parse(prefix)
        .ok_or_else(|| crate::errors::UNKNOWN_RUNTIME.error(prefix))?;
    Ok(ADAPTERS
        .iter()
        .find(|adapter| adapter.0 == language)
        .map(|adapter| adapter as &dyn RuntimeAdapter))
}

impl RuntimeAdapter for SdkAdapter {
    fn preparation_executables(&self) -> &'static [&'static str] {
        match self.0 {
            ForeignLanguage::JavaScript => &["npm"],
            ForeignLanguage::Bash => &["jq"],
            ForeignLanguage::C
            | ForeignLanguage::Cpp
            | ForeignLanguage::Fortran
            | ForeignLanguage::Ada
            | ForeignLanguage::Cobol
            | ForeignLanguage::Haskell
            | ForeignLanguage::Ocaml
            | ForeignLanguage::CommonLisp => &["gcc", "pkg-config", "bash"],
            ForeignLanguage::Swift => &["swift"],
            ForeignLanguage::Erlang => &["erlc", "bash"],
            _ => &[],
        }
    }
    fn family(&self) -> &'static str {
        if self.0 == ForeignLanguage::JavaScript {
            "node"
        } else {
            self.0.canonical()
        }
    }
    fn default_image(&self, version: &str) -> String {
        if self.0 == ForeignLanguage::PowerShell {
            return "mcr.microsoft.com/powershell:7.4-debian-12".into();
        }
        if self.0 == ForeignLanguage::JavaScript {
            return super::node::Node.default_image(version);
        }
        super::foreign_adapter::resolve(self.family())
            .expect("registered language")
            .default_image(version)
    }
    fn shim_filename(&self) -> &'static str {
        "runinator-sdk-project"
    }
    fn shim_source(&self) -> &'static str {
        "sdk-project-v1"
    }
    fn stage(
        &self,
        package: &Path,
        _: &str,
        directory: &Path,
        _: &str,
    ) -> Result<(), SendableError> {
        copy_sources(package, directory)?;
        let files =
            runinator_package_sdk::files(self.0.canonical(), runinator_package_sdk::SDK_VERSION)
                .expect("registered SDK");
        for (name, bytes) in files {
            let target = directory.join(name);
            if target.exists() {
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
            }
            fs::write(target, bytes)
                .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
        }
        if self.0 == ForeignLanguage::JavaScript {
            fs::write(
                directory.join("_runinator_shim.mjs"),
                super::node::Node.shim_source(),
            )
            .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
        }
        Ok(())
    }
    fn preparation(&self, adapter: &str, environment: &str) -> Vec<Vec<String>> {
        let executable = format!(
            "{environment}/runinator-package{}",
            if environment.starts_with("/environment") {
                ""
            } else {
                std::env::consts::EXE_SUFFIX
            }
        );
        let args: Vec<String> = match self.0 {
            ForeignLanguage::Go => vec![
                "go".into(),
                "build".into(),
                "-mod=readonly".into(),
                "-o".into(),
                executable,
                ".".into(),
            ],
            ForeignLanguage::Rust => vec![
                "cargo".into(),
                "build".into(),
                "--locked".into(),
                "--release".into(),
                "--bin".into(),
                "runinator-package".into(),
                "--manifest-path".into(),
                format!("{adapter}/Cargo.toml"),
                "--target-dir".into(),
                format!("{environment}/target"),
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
                    format!("{adapter}/package.{extension}"),
                    "--configuration".into(),
                    "Release".into(),
                    "--output".into(),
                    format!("{environment}/bin"),
                    "--artifacts-path".into(),
                    format!("{environment}/dotnet"),
                ]
            }
            ForeignLanguage::JavaScript => vec![
                "node".into(),
                format!("{adapter}/.runinator-sdk/javascript/build.mjs"),
                adapter.into(),
                environment.into(),
            ],
            ForeignLanguage::Swift => vec![
                "swift".into(),
                "build".into(),
                "--package-path".into(),
                adapter.into(),
                "--scratch-path".into(),
                format!("{environment}/swift"),
                "--cache-path".into(),
                format!("{environment}/swift-cache"),
                "--configuration".into(),
                "release".into(),
            ],
            ForeignLanguage::Erlang => vec![
                "bash".into(),
                format!("{adapter}/.runinator-sdk/erlang/build.sh"),
                adapter.into(),
                environment.into(),
            ],
            ForeignLanguage::C
            | ForeignLanguage::Cpp
            | ForeignLanguage::Fortran
            | ForeignLanguage::Ada
            | ForeignLanguage::Cobol
            | ForeignLanguage::Haskell
            | ForeignLanguage::Ocaml
            | ForeignLanguage::CommonLisp => vec![
                "bash".into(),
                format!("{adapter}/.runinator-sdk/native/build.sh"),
                self.0.canonical().into(),
                adapter.into(),
                environment.into(),
            ],
            _ => return Vec::new(),
        };
        vec![args]
    }
    fn prepared_command(&self, adapter: &str, environment: &str) -> Vec<String> {
        match self.0 {
            ForeignLanguage::Rust => vec![format!(
                "{environment}/target/release/runinator-package{}",
                if environment.starts_with("/environment") {
                    ""
                } else {
                    std::env::consts::EXE_SUFFIX
                }
            )],
            ForeignLanguage::CSharp | ForeignLanguage::FSharp | ForeignLanguage::VbNet => vec![
                "dotnet".into(),
                format!("{environment}/bin/runinator-package.dll"),
            ],
            ForeignLanguage::JavaScript => vec![
                "node".into(),
                format!("{adapter}/_runinator_shim.mjs"),
                format!("{environment}/node"),
            ],
            ForeignLanguage::Swift => {
                vec![format!("{environment}/swift/release/runinator-package")]
            }
            ForeignLanguage::Bash => vec!["bash".into(), format!("{adapter}/main.sh")],
            ForeignLanguage::Ruby => vec!["ruby".into(), format!("{adapter}/main.rb")],
            ForeignLanguage::Perl => vec![
                "perl".into(),
                format!("-I{adapter}/.runinator-sdk/perl"),
                format!("{adapter}/main.pl"),
            ],
            ForeignLanguage::Php => vec!["php".into(), format!("{adapter}/main.php")],
            ForeignLanguage::PowerShell => vec![
                "pwsh".into(),
                "-NoLogo".into(),
                "-NoProfile".into(),
                "-NonInteractive".into(),
                "-File".into(),
                format!("{adapter}/main.ps1"),
            ],
            ForeignLanguage::CommonLisp => vec![
                "sbcl".into(),
                "--noinform".into(),
                "--disable-debugger".into(),
                "--script".into(),
                format!("{adapter}/main.lisp"),
            ],
            ForeignLanguage::Erlang => vec!["escript".into(), format!("{adapter}/main.escript")],
            _ => vec![format!(
                "{environment}/runinator-package{}",
                if environment.starts_with("/environment") {
                    ""
                } else {
                    std::env::consts::EXE_SUFFIX
                }
            )],
        }
    }
    fn container_preparation(&self) -> Vec<Vec<String>> {
        if self.0 == ForeignLanguage::Bash {
            return vec![vec![
                "apk".into(),
                "add".into(),
                "--no-cache".into(),
                "jq".into(),
            ]];
        }
        if matches!(
            self.0,
            ForeignLanguage::C
                | ForeignLanguage::Cpp
                | ForeignLanguage::Fortran
                | ForeignLanguage::Ada
                | ForeignLanguage::Cobol
                | ForeignLanguage::Haskell
                | ForeignLanguage::Ocaml
                | ForeignLanguage::CommonLisp
        ) {
            return vec![
                vec!["apt-get".into(), "update".into()],
                vec![
                    "apt-get".into(),
                    "install".into(),
                    "-y".into(),
                    "--no-install-recommends".into(),
                    "gcc".into(),
                    "pkg-config".into(),
                    "libjson-c-dev".into(),
                ],
            ];
        }
        Vec::new()
    }
    fn command(&self, runtime_dir: &str) -> Vec<String> {
        self.prepared_command(runtime_dir, runtime_dir)
    }
}

fn copy_sources(source: &Path, destination: &Path) -> Result<(), SendableError> {
    let unreadable =
        |error: std::io::Error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string());
    fs::create_dir_all(destination).map_err(unreadable)?;
    for entry in fs::read_dir(source).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some(
                ".git"
                    | ".prepared"
                    | "target"
                    | "node_modules"
                    | "build"
                    | "bin"
                    | "obj"
                    | "__pycache__"
                    | ".runinator-dev"
                    | ".runinator-supervisor"
            )
        ) {
            continue;
        }
        let kind = entry.file_type().map_err(unreadable)?;
        if kind.is_symlink() {
            return Err(crate::errors::INVALID_REQUEST.error("SDK source symlinks are unsupported"));
        }
        let target = destination.join(name);
        if kind.is_dir() {
            copy_sources(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target).map_err(unreadable)?;
        }
    }
    Ok(())
}
