# Releases and packaging

Use this guide to synchronize workspace versioning and package edition-specific releases and the
macOS runtime applications.

## Versioning

Runinator uses one `major.minor.build` version across the Cargo workspace, command center, VS Code
extension, packaged backend apps, release archives, and container images. Major and minor are
release decisions and are set in the root `Cargo.toml`; the build is the full-history Git commit
count. Release CI runs `node scripts/set-workspace-version.mjs` after a full checkout to resolve the
build number and synchronize the non-Cargo manifests. Container builds receive the same version as
an OCI label, and the default Kubernetes tag is `<version>-kube-<timestamp>`.

To prepare a manual major or minor bump, edit the root workspace version and run:

```bash
node scripts/set-workspace-version.mjs
cargo metadata --no-deps --format-version 1 >/dev/null
```


## Package macOS Runtime Apps

The Rust services and desktop agent remain normal binaries. On macOS, you can
also package them as `.app` bundles with the Runinator icon:

```bash
cargo install cargo-packager --version 0.11.8 --locked
scripts/package-macos-backend-apps.sh --release
```

The script creates `.app` bundles for broker, web service, waker, headless
worker, desktop agent, the control CLI (`runinatorctl`), standalone host, and supervisor under
`target/macos-apps`.

The macOS release archive places **Runinator Desktop Agent.app** at its top
level. Launch that bundle rather than its executable under `Contents/MacOS`:
macOS reads the bundle's `Info.plist` at launch to show **Runinator Desktop
Agent** in the Dock. The bundle also contains `keychain-export` and the one-shot
`runinator-adapter-host` in `Contents/Resources`; approved execution profiles and
profile-backed GitHub polling therefore do not rely on the launch environment's `PATH` for
Runinator helpers. Profile-backed GitHub polling still requires the GitHub CLI itself to be
installed and authenticated before the profile is collected; Kubernetes adapter-host and worker
images include the CLI for both stored-token and profile-backed polling.

For macOS development, `bash scripts/start-desktop-agent.sh` builds the workspace and launches
the desktop-agent binary. Its build stages that same helper, so the profile command works
from a clean checkout without a separate `xtask` build.

## Edition archives

Release CI publishes three archives per operating system. Each archive contains only the software
products that belong to that edition, plus an `edition.json` machine-readable manifest:

| Edition | Runtime products | Durable data |
| --- | --- | --- |
| Personal | standalone host, control CLI, desktop agent, Command Center | `~/.runinator` |
| Team | standalone host, control CLI, desktop agent, Command Center | `~/.runinator` |
| Distributed | split web, engine, worker, waker, archive, blob, broker, bootstrap, adapter, and supervisor services; control CLI, desktop agent, Command Center | Kubernetes shared storage |

Personal and Team use the same standalone executable because those profiles are deliberately
runtime-switchable. Its SQLite database contains settings, secrets, and durable engine state;
blobs, logs, workspaces, credentials, caches, and process state also default beneath
`~/.runinator`. `RUNINATOR_HOME` changes that root explicitly. Workspace source directories and
operator-supplied external PostgreSQL databases are not copied into the application data root.
The Personal Command Center installer also embeds the standalone runtime and control CLI so it can
start locally without a separate terminal. Team and Distributed Command Center bundles remain
clients of their configured services.

To exercise the publish layout locally after building the release binaries and Command Center,
run:

```powershell
pwsh scripts/package-release-editions.ps1 -Version <version> -AssetSuffix macos-x64 -BackendAppsDir target/backend-apps
```

The edition/product mapping is maintained in `scripts/release-editions.json`. Distributed also
contains the Kubernetes manifests; cluster persistence continues to use the configured database,
object-store, and persistent-volume shares.
