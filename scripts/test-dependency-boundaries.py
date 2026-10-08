#!/usr/bin/env python3
"""Regression fixtures for independent Cargo feature resolution at architecture boundaries."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("dependency_boundaries", Path(__file__).with_name("check-dependency-boundaries.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


def dep(name, **kwargs):
    return {"name": name, "rename": None, "kind": None, "target": None, "optional": False,
            "uses_default_features": True, "features": [], **kwargs}


def graph(definitions):
    packages, nodes = [], []
    for name, (features, dependencies) in definitions.items():
        packages.append({"id": name, "name": name, "features": features, "dependencies": dependencies})
        nodes.append({"id": name, "deps": [{"name": module.crate_name(edge.get("rename") or edge["name"]), "pkg": edge["name"], "dep_kinds": [{"kind": edge["kind"], "target": edge["target"]}]} for edge in dependencies]})
    return module.ProductionGraph({"packages": packages, "workspace_members": list(definitions), "resolve": {"nodes": nodes}})


class FeatureBoundaryTests(unittest.TestCase):
    def test_required_transitive_path(self):
        g = graph({"root": ({}, [dep("middle")]), "middle": ({}, [dep("sqlx")]), "sqlx": ({}, [])})
        self.assertEqual(g.violations("root", {"sqlx"}), ["root -> middle -> sqlx"])

    def test_default_and_explicit_optional_activation(self):
        g = graph({"root": ({"default": ["native"], "native": ["dep:sqlx"]}, [dep("sqlx", optional=True)]), "sqlx": ({}, [])})
        self.assertTrue(g.violations("root", {"sqlx"}))
        self.assertFalse(g.violations("root", {"sqlx"}, default_features=False))
        self.assertTrue(g.violations("root", {"sqlx"}, default_features=False, features=["native"]))

    def test_aliases_use_canonical_package_names(self):
        g = graph({"root": ({"default": ["renamed/driver"]}, [dep("middle", rename="renamed", optional=True)]), "middle": ({"driver": ["dep:sqlx"]}, [dep("sqlx", optional=True)]), "sqlx": ({}, [])})
        self.assertEqual(g.violations("root", {"sqlx"}), ["root -> middle -> sqlx"])

    def test_weak_features_do_not_activate_optional_dependency(self):
        g = graph({"root": ({"default": ["middle?/driver"], "runtime": ["dep:middle"]}, [dep("middle", optional=True)]), "middle": ({"driver": ["dep:sqlx"]}, [dep("sqlx", optional=True)]), "sqlx": ({}, [])})
        self.assertFalse(g.violations("root", {"sqlx"}))
        self.assertTrue(g.violations("root", {"sqlx"}, features=["runtime"]))

    def test_explicit_dependency_features_and_defaults_disabled(self):
        g = graph({"root": ({}, [dep("middle", uses_default_features=False)]), "middle": ({"default": ["dep:sqlx"], "driver": ["dep:sqlx"]}, [dep("sqlx", optional=True)]), "sqlx": ({}, [])})
        self.assertFalse(g.violations("root", {"sqlx"}))
        g.packages["root"]["dependencies"][0]["features"] = ["driver"]
        self.assertTrue(g.violations("root", {"sqlx"}))

    def test_target_dependencies_are_checked_and_dev_build_are_excluded(self):
        g = graph({"root": ({}, [dep("sqlx", target='cfg(unix)'), dep("test-helper", kind="dev"), dep("build-helper", kind="build")]), "sqlx": ({}, []), "test-helper": ({}, []), "build-helper": ({}, [])})
        self.assertEqual(g.violations("root", {"sqlx", "test-helper", "build-helper"}), ["root -> sqlx"])

    def test_host_features_do_not_contaminate_contract_roots(self):
        g = graph({"catalog": ({"runtime": ["dep:plugin"]}, [dep("plugin", optional=True)]), "host": ({}, [dep("catalog", features=["runtime"])]), "plugin": ({}, [])})
        self.assertTrue(g.violations("host", {"plugin"}))
        self.assertFalse(g.violations("catalog", {"plugin"}))
        self.assertTrue(g.violations("catalog", {"plugin"}, features=["runtime"]))

    def test_features_union_within_one_root_reaches_a_fixed_point(self):
        g = graph({"root": ({}, [dep("a"), dep("middle")]), "a": ({}, [dep("middle", features=["driver"])]), "middle": ({"driver": ["dep:sqlx"]}, [dep("sqlx", optional=True)]), "sqlx": ({}, [])})
        self.assertTrue(g.violations("root", {"sqlx"}))

    def test_library_names_may_differ_from_package_names(self):
        g = graph({"root": ({}, [dep("redox_syscall", target='cfg(target_os = "redox")')]), "redox_syscall": ({}, [])})
        g.nodes["root"]["deps"][0]["name"] = "syscall"
        self.assertEqual(g.violations("root", {"redox_syscall"}), ["root -> redox_syscall"])

    def test_required_target_edge_does_not_activate_optional_sibling(self):
        g = graph({"root": ({}, [dep("middle", optional=True), dep("middle", target='cfg(unix)')]), "middle": ({}, [])})
        g.nodes["root"]["deps"] = [g.nodes["root"]["deps"][1]]
        self.assertTrue(g.violations("root", {"middle"}))

    def test_multiple_versions_use_resolved_ids(self):
        metadata = {"workspace_members": ["root"], "packages": [{"id": "root", "name": "root", "features": {}, "dependencies": [dep("middle", rename="old-middle")]}, {"id": "middle@1", "name": "middle", "features": {}, "dependencies": []}, {"id": "middle@2", "name": "middle", "features": {}, "dependencies": [dep("sqlx")]}, {"id": "sqlx", "name": "sqlx", "features": {}, "dependencies": []}], "resolve": {"nodes": [{"id": "root", "deps": [{"name": "old_middle", "pkg": "middle@1", "dep_kinds": [{"kind": None, "target": None}]}]}, {"id": "middle@1", "deps": []}, {"id": "middle@2", "deps": [{"name": "sqlx", "pkg": "sqlx", "dep_kinds": [{"kind": None, "target": None}]}]}, {"id": "sqlx", "deps": []}]}}
        self.assertFalse(module.ProductionGraph(metadata).violations("root", {"sqlx"}))


if __name__ == "__main__":
    unittest.main()
