#[allow(unused_imports)]
use super::*;

pub trait ForeignLanguageAdapter: Sync {
    fn canonical(&self) -> &'static str;
    fn source_filename(&self) -> &'static str;
    fn runner_filename(&self) -> &'static str;
    fn runner_source(&self) -> &'static str;
    fn additional_files(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }
    fn default_executable(&self) -> &'static str {
        match self.canonical() {
            "python" => "python",
            "javascript" => "node",
            "bash" => "bash",
            "commonlisp" => "sbcl",
            "cobol" => "cobc",
            "c" => "gcc",
            "cpp" => "g++",
            "fortran" => "gfortran",
            "ada" => "gnatmake",
            "haskell" => "ghc",
            "ocaml" => "ocamlfind",
            "erlang" => "escript",
            "ruby" => "ruby",
            "perl" => "perl",
            "php" => "php",
            "go" => "go",
            "rust" => "rustc",
            "swift" => "swiftc",
            "powershell" => "pwsh",
            "csharp" | "fsharp" | "vbnet" => "dotnet",
            _ => unreachable!("registered adapter has a default executable"),
        }
    }
}
