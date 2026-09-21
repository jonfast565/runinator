use super::*;

#[derive(Debug, Subcommand)]
pub enum SettingsCommands {
    /// List stored settings (secrets and config) without their values.
    List {
        /// Only show one kind.
        #[arg(long, value_enum)]
        kind: Option<CliSettingKind>,
    },
    /// Get a config value. Secret values are write-only and are never returned.
    Get {
        scope: String,
        name: String,
        /// Which store the slot lives in.
        #[arg(long, value_enum, default_value_t = CliSettingKind::Secret)]
        kind: CliSettingKind,
    },
    /// Store a setting value. Provide VALUE inline or read it from --value-file. For config,
    /// the value is parsed as json and validated against the schema (required once per slot via
    /// --schema; reused on later updates); for secrets the value is stored verbatim.
    Set {
        scope: String,
        name: String,
        /// inline value; omit when reading from --value-file.
        value: Option<String>,
        /// read the value from a file instead of the VALUE argument.
        #[arg(long, value_name = "PATH", conflicts_with = "value")]
        value_file: Option<PathBuf>,
        /// Which store the slot lives in. Required: a config value written into the secret store
        /// is accepted silently and then never resolves as config, so the kind is chosen rather
        /// than defaulted.
        #[arg(long, value_enum)]
        kind: CliSettingKind,
        /// JSON-schema for a config value (json text), required on first write of a config slot.
        #[arg(long)]
        schema: Option<String>,
        /// RFC 3339 expiry timestamp for secrets.
        #[arg(long)]
        expires_at: Option<DateTime<Utc>>,
    },
    /// Import settings from an `.rrx` source containing a `settings` block. JSON is not accepted.
    Import { file: PathBuf },
    /// Move or rename a setting while preserving its durable id.
    Move {
        id: Uuid,
        #[arg(long)]
        scope: String,
        #[arg(long)]
        name: String,
        #[arg(long, value_enum)]
        kind: CliSettingKind,
    },
    /// Delete a setting.
    Delete {
        scope: String,
        name: String,
        /// Which store the slot lives in.
        #[arg(long, value_enum, default_value_t = CliSettingKind::Secret)]
        kind: CliSettingKind,
    },
}
