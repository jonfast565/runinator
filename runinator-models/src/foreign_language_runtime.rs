//! foreign code behavior for the workflow interpreter.

const COMMON_LISP_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends cl-alexandria cl-trivial-gray-streams cl-yason
rm -rf /var/lib/apt/lists/*"#;

const COBOL_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gnucobol
rm -rf /var/lib/apt/lists/*"#;

const C_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gcc libc6-dev
rm -rf /var/lib/apt/lists/*"#;

const CPP_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends g++
rm -rf /var/lib/apt/lists/*"#;

const FORTRAN_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gfortran
rm -rf /var/lib/apt/lists/*"#;

const ADA_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gnat
rm -rf /var/lib/apt/lists/*"#;

const HASKELL_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ghc libghc-aeson-dev
rm -rf /var/lib/apt/lists/*"#;

const OCAML_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ocaml ocaml-findlib libyojson-ocaml-dev
rm -rf /var/lib/apt/lists/*"#;

const ERLANG_SETUP: &str = r#"apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends erlang-nox erlang-jiffy
rm -rf /var/lib/apt/lists/*"#;

pub struct ForeignLanguageRuntime {
    pub canonical: &'static str,
    pub image: &'static str,
    pub prepare: Vec<Vec<String>>,
    pub executable: &'static str,
}

impl ForeignLanguageRuntime {
    pub fn for_language(language: &str) -> Option<Self> {
        use crate::foreign_languages::ForeignLanguage;
        let language = ForeignLanguage::parse(language)?;
        let (image, setup, executable) = match language {
            ForeignLanguage::Python => ("python:3.14.7", "", "python"),
            ForeignLanguage::JavaScript => ("node:22", "", "node"),
            ForeignLanguage::Bash => ("bash:5.2", "", "bash"),
            ForeignLanguage::CommonLisp => (
                "clfoundation/sbcl:2.6.1-bookworm",
                COMMON_LISP_SETUP,
                "sbcl",
            ),
            ForeignLanguage::Cobol => ("debian:bookworm-slim", COBOL_SETUP, "cobc"),
            ForeignLanguage::C => ("debian:bookworm-slim", C_SETUP, "gcc"),
            ForeignLanguage::Cpp => ("debian:bookworm-slim", CPP_SETUP, "g++"),
            ForeignLanguage::Fortran => ("debian:bookworm-slim", FORTRAN_SETUP, "gfortran"),
            ForeignLanguage::Ada => ("debian:bookworm-slim", ADA_SETUP, "gnatmake"),
            ForeignLanguage::Haskell => ("debian:bookworm-slim", HASKELL_SETUP, "ghc"),
            ForeignLanguage::Ocaml => ("debian:bookworm-slim", OCAML_SETUP, "ocamlfind"),
            ForeignLanguage::Erlang => ("debian:bookworm-slim", ERLANG_SETUP, "escript"),
            ForeignLanguage::Rust => ("rust:1.98.1-slim", "", "rustc"),
            ForeignLanguage::Ruby => ("ruby:3.3", "", "ruby"),
            ForeignLanguage::Perl => ("perl:5.40", "", "perl"),
            ForeignLanguage::Php => ("php:8.3-cli", "", "php"),
            ForeignLanguage::Go => ("golang:1.26", "", "go"),
            ForeignLanguage::Swift => ("swift:6.3", "", "swiftc"),
            ForeignLanguage::PowerShell => ("mcr.microsoft.com/dotnet/sdk:8.0", "", "pwsh"),
            ForeignLanguage::CSharp | ForeignLanguage::FSharp | ForeignLanguage::VbNet => {
                ("mcr.microsoft.com/dotnet/sdk:10.0", "", "dotnet")
            }
        };
        Some(Self {
            canonical: language.canonical(),
            image,
            prepare: if setup.is_empty() {
                Vec::new()
            } else {
                vec![vec!["sh".into(), "-eu".into(), "-c".into(), setup.into()]]
            },
            executable,
        })
    }
}
