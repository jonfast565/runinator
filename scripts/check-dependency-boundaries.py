#!/usr/bin/env python3
"""Check feature-selected production paths using Cargo's resolved package identities.

Cargo supplies the complete package/edge inventory, including aliases, workspace inheritance,
target dependencies, and external packages. Resolve features independently for each protected root
rather than consuming the workspace-unified feature set. Check every target's normal dependencies;
dev/build dependencies are excluded. Metadata's --all-features is inventory only, not activation.
"""
from collections import deque
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent.parent
RULES = {
    "runinator-ws-runtime": {"runinator-supervisor"},
    "runinator-engine": {"runinator-tui", "runinator-api", "runinator-database"},
    "runinator-runtime": {"runinator-engine", "runinator-ws", "runinator-api", "runinator-database", "runinator-plugin", "runinator-sandbox", "sqlx"},
    "runinator-provider-metadata": {"runinator-plugin", "runinator-sandbox", "sqlx", "reqwest"},
    "runinator-provider-catalog": {"runinator-plugin", "runinator-sandbox", "sqlx", "reqwest"},
    "runinator-pack": {"runinator-plugin", "runinator-sandbox", "sqlx"},
    "runinator-adapter-contract": {"runinator-plugin", "libloading"},
    "runinator-ws-core": {"runinator-database", "sqlx"},
    "runinator-settings": {"runinator-engine", "runinator-runtime", "runinator-ws", "runinator-worker", "runinator-api", "runinator-database", "sqlx"},
}


def crate_name(alias):
    return alias.replace("-", "_")


class ProductionGraph:
    def __init__(self, metadata):
        self.packages = {package["id"]: package for package in metadata["packages"]}
        self.nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
        self.roots = {self.packages[package_id]["name"]: package_id for package_id in metadata["workspace_members"]}

    def dependency_id(self, package_id, dependency):
        alias = crate_name(dependency.get("rename") or dependency["name"])
        matches = {
            edge["pkg"] for edge in self.nodes[package_id]["deps"]
            if self.packages[edge["pkg"]]["name"] == dependency["name"]
            and (dependency.get("rename") is None or edge["name"] == alias) and any(
                kind["kind"] is None and kind["target"] == dependency.get("target")
                for kind in edge["dep_kinds"]
            )
        }
        if len(matches) != 1:
            raise ValueError(f"cannot resolve normal dependency {alias} of {self.packages[package_id]['name']}: {matches}")
        return matches.pop()

    def selected_dependencies(self, package, requested):
        dependencies = [dep for dep in package["dependencies"] if dep["kind"] is None]
        aliases = {dep.get("rename") or dep["name"] for dep in dependencies}
        active = set()
        child_features = {}
        pending = list(requested)
        seen = set()
        while pending:
            feature = pending.pop()
            if feature in seen:
                continue
            seen.add(feature)
            if feature.startswith("dep:"):
                active.add(feature[4:])
            elif "/" in feature:
                alias, child_feature = feature.split("/", 1)
                weak = alias.endswith("?")
                alias = alias.removesuffix("?")
                if not weak:
                    active.add(alias)
                child_features.setdefault(alias, set()).add(child_feature)
            elif feature in package["features"]:
                pending.extend(package["features"][feature])
            elif feature in aliases:
                active.add(feature)
        return [(dep, child_features.get(dep.get("rename") or dep["name"], set()))
                for dep in dependencies if not dep["optional"] or (dep.get("rename") or dep["name"]) in active]

    def resolve(self, root, features=(), default_features=True):
        root_id = self.roots[root]
        requested = {root_id: set(features) | ({"default"} if default_features else set())}
        pending = deque([root_id])
        graph = {}
        while pending:
            package_id = pending.popleft()
            package = self.packages[package_id]
            children = set()
            for dependency, propagated in self.selected_dependencies(package, requested[package_id]):
                child_id = self.dependency_id(package_id, dependency)
                children.add(child_id)
                selected = set(dependency["features"]) | propagated
                if dependency["uses_default_features"]:
                    selected.add("default")
                if child_id not in requested:
                    requested[child_id] = selected
                    pending.append(child_id)
                elif not selected <= requested[child_id]:
                    requested[child_id].update(selected)
                    pending.append(child_id)
            graph[package_id] = children
        return root_id, graph

    def violations(self, root, forbidden, **options):
        root_id, graph = self.resolve(root, **options)
        pending = deque([(root_id, [root])])
        seen = set()
        violations = []
        while pending:
            package_id, path = pending.popleft()
            if package_id in seen:
                continue
            seen.add(package_id)
            name = self.packages[package_id]["name"]
            if name in forbidden:
                violations.append(" -> ".join(path))
            for child in sorted(graph.get(package_id, ())):
                pending.append((child, path + [self.packages[child]["name"]]))
        return violations


def main():
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--all-features"
    ], cwd=ROOT))
    graph = ProductionGraph(metadata)
    errors = [path for root, forbidden in RULES.items() for path in graph.violations(root, forbidden)]
    if errors:
        raise SystemExit("Forbidden dependency paths:\n" + "\n".join(errors))
    print(f"dependency boundaries: ok ({len(RULES)} independently resolved roots)")


if __name__ == "__main__":
    main()
