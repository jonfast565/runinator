#!/usr/bin/env python3
"""Fixtures for type ownership, separated test modules, and generated-directory pruning."""
from pathlib import Path
import runpy
import tempfile
import unittest

guard = runpy.run_path(str(Path(__file__).with_name("check-rust-type-layout.py")))


class RustSourceLayoutTests(unittest.TestCase):
    def test_nested_types_do_not_count_as_file_scope_types(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "owner.rs"
            path.write_text("struct Owner; fn helper() { struct Local; } enum Another {}")
            self.assertEqual([item[1] for item in guard["declarations"](path)], ["Owner", "Another"])

    def test_literals_and_nested_comments_do_not_create_declarations_or_test_modules(self):
        source = '''const TEXT: &str = r##"struct Hidden; #[cfg(test)] mod tests {}"##;
/* outer /* inner */ enum Hidden {} #[cfg(test)] mod tests {} */
struct Visible;
'''
        masked = guard["mask_source"](source)
        self.assertEqual(guard["inline_test_modules"](masked), [])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "visible.rs"
            path.write_text(source)
            self.assertEqual([item[1] for item in guard["declarations"](path)], ["Visible"])

    def test_inline_test_modules_are_found_with_any_name(self):
        source = "#[cfg(test)]\n#[allow(dead_code)]\nmod policy_cases { #[test] fn case() {} }"
        self.assertEqual(guard["inline_test_modules"](guard["mask_source"](source)), [("policy_cases", 1)])

    def test_external_test_modules_are_allowed(self):
        source = '#[cfg(test)]\n#[path = "owner_tests.rs"]\nmod tests;'
        self.assertEqual(guard["inline_test_modules"](guard["mask_source"](source)), [])

    def test_generated_directories_are_pruned(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "src" / "owner.rs"
            source.parent.mkdir()
            source.write_text("struct Owner;")
            for name in guard["SKIP_PARTS"]:
                ignored = root / name / "generated.rs"
                ignored.parent.mkdir()
                ignored.write_text("struct Generated; enum Other {}")
            self.assertEqual(guard["rust_sources"](root), [source])


if __name__ == "__main__":
    unittest.main()
