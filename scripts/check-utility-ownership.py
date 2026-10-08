#!/usr/bin/env python3
"""Enforce utility dependency boundaries and removal of superseded public owners."""
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parent.parent
workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
errors = []
for owner in ["runinator-platform", "runinator-hash"]:
    manifest = tomllib.loads((ROOT / owner / "Cargo.toml").read_text())
    for section in ["dependencies", "dev-dependencies", "build-dependencies"]:
        for name in manifest.get(section, {}):
            if name.startswith("runinator-") or name in {"axum", "sqlx", "diesel", "rusqlite", "tokio-postgres", "mysql"}:
                errors.append(f"{owner}: forbidden domain/database dependency {name}")
    if owner == "runinator-platform":
        features = manifest["features"]
        if set(["native", "runtime", "http", "http-async", "http-blocking"]) - features.keys():
            errors.append("platform: required explicit feature missing")
        pending = list(features.get("default", []))
        seen = set()
        while pending:
            feature = pending.pop()
            if feature in seen:
                continue
            seen.add(feature)
            if feature in {"native", "runtime", "http-async", "http-blocking", "dep:reqwest", "dep:tokio"}:
                errors.append(f"platform: nonportable default feature {feature}")
            pending.extend(features.get(feature, []))

removed = {
    "runinator-models/src/errors.rs": [r"pub (?:use|type|struct|trait|enum).*\b(?:SendableError|RuntimeError|ErrorDescriptor|EngineErrors|ProviderErrors)\b"],
    "runinator-models/src/lib.rs": [r"pub mod validation"],
    "runinator-provider-support/src/lib.rs": [r"pub mod (?:process|process_runner|polling);", r"pub use .*SendableError", r"pub fn sanitize_file_stem"],
    "runinator-plugin/src/lib.rs": [r"pub mod cancellation_token"],
    "runinator-supervisor/src/lib.rs": [r"pub mod os;"],
    "runinator-workspace/src/lib.rs": [r"pub fn digest\b"],
}
for name, patterns in removed.items():
    source = (ROOT / name).read_text()
    for pattern in patterns:
        if re.search(pattern, source):
            errors.append(f"{name}: superseded utility export {pattern}")

for member in workspace["members"]:
    if member in ["runinator-platform", "runinator-hash"]:
        continue
    for path in (ROOT / member / "src").rglob("*.rs"):
        if "tests" in str(path.relative_to(ROOT)):
            continue  # independent fixture implementations remain useful test oracles
        if re.search(r"^\s*(?:use|pub use)\s+(?:sha2|hmac|blake3|base64)::", path.read_text(), re.M):
            errors.append(f"{path.relative_to(ROOT)}: cryptographic/codec implementation outside canonical owners")

inventory = (ROOT / "docs/utility-migration-inventory.md").read_text()
for member in workspace["members"]:
    if f"| `{member}` |" not in inventory:
        errors.append(f"inventory: missing workspace member {member}")
if errors:
    raise SystemExit("\n".join(errors))
print(f"utility ownership: ok ({len(workspace['members'])} workspace members)")
