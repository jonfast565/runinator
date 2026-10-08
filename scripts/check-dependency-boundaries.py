#!/usr/bin/env python3
"""Check required production dependencies at contract and authoring boundaries."""
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parent.parent
workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
graph = {}
for member in workspace["members"]:
    manifest = tomllib.loads((ROOT / member / "Cargo.toml").read_text())
    graph[manifest["package"]["name"]] = [
        name for name, spec in manifest.get("dependencies", {}).items()
        if not isinstance(spec, dict) or not spec.get("optional", False)
    ]

rules = {
    "runinator-ws-runtime": {"runinator-supervisor"},
    "runinator-engine": {"runinator-tui", "runinator-api", "runinator-database"},
    "runinator-provider-metadata": {"runinator-plugin", "runinator-sandbox", "sqlx", "reqwest"},
    "runinator-pack": {"runinator-plugin", "runinator-sandbox", "sqlx"},
    "runinator-adapter-contract": {"runinator-plugin", "libloading"},
    "runinator-ws-core": {"runinator-database", "sqlx"},
}
errors = []
for owner, forbidden in rules.items():
    pending = [(owner, [owner])]
    seen = set()
    while pending:
        name, path = pending.pop()
        if name in seen:
            continue
        seen.add(name)
        if name in forbidden:
            errors.append(" -> ".join(path))
        pending.extend((dep, path + [dep]) for dep in graph.get(name, []))
if errors:
    raise SystemExit("Forbidden dependency paths:\n" + "\n".join(errors))
print(f"dependency boundaries: ok ({len(rules)} roots)")
