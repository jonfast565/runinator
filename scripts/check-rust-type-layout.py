#!/usr/bin/env python3
"""Check file-scope type ownership and separation of Rust test modules."""

from __future__ import annotations

import os
import re
import sys
from pathlib import Path


DECLARATION = re.compile(r"\b(struct|trait|enum)\s+([A-Za-z_][A-Za-z0-9_]*)")
RAW_STRING_START = re.compile(r'(?:b)?r(#+)?"')
INLINE_TEST_MODULE = re.compile(
    r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*"
    r"(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?"
    r"mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{"
)
SKIP_PARTS = {".git", "build", "target", "node_modules", "dist", ".pnpm-store", ".runinator-supervisor"}


def mask_source(source: str) -> str:
    """Hide comments and literals while preserving newlines and positions."""
    chars = list(source)
    index = 0
    length = len(source)
    state = "code"
    raw_hashes = 0
    block_depth = 0

    while index < length:
        if state == "code":
            if source.startswith("//", index):
                chars[index] = chars[index + 1] = " "
                index += 2
                state = "line_comment"
                continue
            if source.startswith("/*", index):
                chars[index] = chars[index + 1] = " "
                index += 2
                state = "block_comment"
                block_depth = 1
                continue

            raw_start = RAW_STRING_START.match(source, index)
            if raw_start:
                raw_hashes = len(raw_start.group(1) or "")
                end = index + len(raw_start.group(0))
                for position in range(index, end):
                    if source[position] != "\n":
                        chars[position] = " "
                index = end
                state = "raw_string"
                continue

            if source[index] == '"':
                chars[index] = " "
                index += 1
                state = "string"
                continue
            if source[index] == "'" and index + 2 < length and source[index + 2] == "'":
                for position in range(index, index + 3):
                    chars[position] = " "
                index += 3
                continue
            index += 1
            continue

        if state == "line_comment":
            if source[index] == "\n":
                state = "code"
            else:
                chars[index] = " "
            index += 1
            continue

        if state == "block_comment":
            if source.startswith("/*", index):
                chars[index] = chars[index + 1] = " "
                index += 2
                block_depth += 1
                continue
            if source.startswith("*/", index):
                chars[index] = chars[index + 1] = " "
                index += 2
                block_depth -= 1
                if block_depth == 0:
                    state = "code"
            else:
                if source[index] != "\n":
                    chars[index] = " "
                index += 1
            continue

        if state == "string":
            if source[index] == "\\":
                chars[index] = " "
                index += 1
                if index < length:
                    chars[index] = " "
                    index += 1
            elif source[index] == '"':
                chars[index] = " "
                index += 1
                state = "code"
            else:
                if source[index] != "\n":
                    chars[index] = " "
                index += 1
            continue

        if source.startswith('"' + ("#" * raw_hashes), index):
            end = index + raw_hashes + 1
            for position in range(index, end):
                chars[position] = " "
            index = end
            state = "code"
        else:
            if source[index] != "\n":
                chars[index] = " "
            index += 1

    return "".join(chars)


def declarations(path: Path, masked: str | None = None) -> list[tuple[str, str, int]]:
    if masked is None:
        masked = mask_source(path.read_text(encoding="utf-8"))
    result: list[tuple[str, str, int]] = []
    for match in DECLARATION.finditer(masked):
        depth = 0
        for character in masked[: match.start()]:
            if character == "{":
                depth += 1
            elif character == "}":
                depth -= 1
        if depth == 0:
            line = masked.count("\n", 0, match.start()) + 1
            result.append((match.group(1), match.group(2), line))
    return result


def rust_sources(root: Path) -> list[Path]:
    result = []
    for directory, children, files in os.walk(root):
        children[:] = [name for name in children if name not in SKIP_PARTS]
        result.extend(Path(directory) / name for name in files if name.endswith(".rs"))
    return sorted(result)


def inline_test_modules(masked: str) -> list[tuple[str, int]]:
    return [
        (match.group(1), masked.count("\n", 0, match.start()) + 1)
        for match in INLINE_TEST_MODULE.finditer(masked)
    ]


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    violations = []
    inline_tests = []
    for path in rust_sources(root):
        masked = mask_source(path.read_text(encoding="utf-8"))
        items = declarations(path, masked)
        if len(items) > 1:
            violations.append((path.relative_to(root), items))
        for name, line in inline_test_modules(masked):
            inline_tests.append((path.relative_to(root), name, line))

    if not violations and not inline_tests:
        print("rust type layout: ok")
        print("rust test layout: ok")
        return 0

    for path, items in violations:
        formatted = ", ".join(f"{kind} {name}:{line}" for kind, name, line in items)
        print(f"{path}: {formatted}", file=sys.stderr)
    if violations:
        print(
            f"rust type layout: {len(violations)} file(s) contain more than one file-scope struct, trait, or enum",
            file=sys.stderr,
        )
    for path, name, line in inline_tests:
        print(f"{path}:{line}: move inline test module {name} to a paired test file", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
