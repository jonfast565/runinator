use super::*;

#[derive(Debug, Subcommand)]
pub enum PackageCommands {
    /// Create a typed SDK package without contacting the control plane.
    Init {
        path: PathBuf,
        #[arg(long)]
        language: String,
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "local")]
        namespace: String,
    },
    /// Check a package directory and print the digest a publish would upload. Runs offline.
    Validate {
        /// Directory holding a `runinator-package.json` manifest.
        path: PathBuf,
    },
    /// Show the canonical export, provider, and runtime contracts without executing source.
    Describe {
        path: PathBuf,
        /// Replace the local manifest with the passively regenerated SDK contract.
        #[arg(long)]
        write: bool,
    },
    /// Install dependencies and compile the package into the local preparation cache.
    Prepare { path: PathBuf },
    /// Invoke a local export through the package executor, optionally checking its JSON result.
    Test {
        path: PathBuf,
        export: String,
        #[arg(long)]
        input: Option<String>,
        #[arg(long = "input-file")]
        input_file: Option<PathBuf>,
        #[arg(long = "expected-file")]
        expected_file: Option<PathBuf>,
    },
    /// Publish one version of a package.
    Publish {
        /// Directory holding a `runinator-package.json` manifest.
        path: PathBuf,
        /// Alias to move onto the new version, overriding the manifest's.
        #[arg(long)]
        alias: Option<String>,
    },
    /// Call a published export and print what it returned.
    Invoke {
        /// Export to call, as `package.export`.
        target: String,
        /// Resolve the version this alias names.
        #[arg(long)]
        alias: Option<String>,
        /// Call this exact version instead of the alias.
        #[arg(long)]
        version: Option<i64>,
        /// Input payload as inline json.
        #[arg(long)]
        input: Option<String>,
        /// Read the input payload from a json file instead.
        #[arg(long = "input-file")]
        input_file: Option<PathBuf>,
    },
    /// List published packages.
    List,
    /// Show one package with its versions, aliases, and exports.
    Show { package: String },
    /// List every published export as a catalog entry.
    Catalog,
    /// List a package's versions.
    Versions { package: String },
    /// Point an alias at a version.
    Alias {
        package: String,
        alias: String,
        /// Target version number. Omitted with no `--from`, the newest version is used.
        #[arg(long)]
        version: Option<i64>,
        /// Target the version another alias currently names.
        #[arg(long)]
        from: Option<String>,
    },
    /// Delete an alias. The version it named is untouched.
    Unalias { package: String, alias: String },
    /// Archive a package while retaining versions pinned by workflows.
    Delete { package: String },
    /// Restore an archived package.
    Restore { package: String },
}
