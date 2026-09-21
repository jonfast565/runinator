#!/usr/bin/env python3
"""Reject pre-0.47 compatibility identifiers in production source."""

from __future__ import annotations

import re
import sys
import os
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SOURCE_SUFFIXES = {".rs", ".ts", ".vue", ".js", ".sh"}
SKIP_PARTS = {".git", "dist", "node_modules", "target", "tests", "fixtures"}

REMOVED = {
    "runtime store role": re.compile(r"\bRuntime" + r"Store\b"),
    "node-run model": re.compile(r"\bWorkflow" + r"NodeRun\b"),
    "pack secrets entry": re.compile(r"\bSECRETS" + r"_ENTRY\b"),
    "subflow id wire key": re.compile(r"[\"']subflow" + r"_id[\"']"),
    "node-run wire key": re.compile(r"\bworkflow_node" + r"_run_id\b"),
    "node-run identity key": re.compile(r"\b(?:owner_)?node" + r"_run_id\b"),
    "platform reconciliation helper": re.compile(r"\breconcile_platform" + r"_organization\b"),
    "deprecated process flag": re.compile(r"--pro" + r"cess\b"),
    "metadata signature fallback": re.compile(r"\bfallback" + r"_signature\b"),
    "run artifact model": re.compile(r"\bNewRun" + r"Artifact\b"),
    "run chunk model": re.compile(r"\bNewRun" + r"Chunk\b"),
}


def production_source(path: Path) -> bool:
    relative = path.relative_to(ROOT)
    if path.suffix not in SOURCE_SUFFIXES or any(
        part in SKIP_PARTS or part.endswith("_tests") for part in relative.parts
    ):
        return False
    if path.name.endswith("_tests.rs") or path.name in {"lib_tests.rs", "tests.rs"}:
        return False
    return relative.parts[0].startswith("runinator-") or relative.parts[0] == "scripts"


def main() -> int:
    failures: list[str] = []
    for directory, names, files in os.walk(ROOT):
        names[:] = [name for name in names if name not in SKIP_PARTS]
        for name in files:
            path = Path(directory, name)
            if not production_source(path):
                continue
            text = path.read_text(encoding="utf-8")
            for label, pattern in REMOVED.items():
                for match in pattern.finditer(text):
                    line = text.count("\n", 0, match.start()) + 1
                    failures.append(
                        f"{path.relative_to(ROOT)}:{line}: removed {label}: {match.group(0)}"
                    )

    if failures:
        print("pre-0.47 compatibility guard failed:", file=sys.stderr)
        print("\n".join(failures), file=sys.stderr)
        return 1
    print("pre-0.47 compatibility guard passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
