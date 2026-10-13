import ast
import json
import tempfile
import unittest
from pathlib import Path

from runinator_sdk import action, invoke
from runinator_sdk.source import describe_source


def manifest(provider=True):
    value = {
        "name": "example",
        "namespace": "tests",
        "runtime": {"runtime": "python3.14.7", "execution": "host", "prepare": ["never execute"]},
        "alias": None,
        "exports": [
            {
                "name": "calculate",
                "handler": "actions.calculate",
                "limits": {"timeout_secs": 12},
                "input": [],
                "output": [],
            }
        ],
    }
    if provider:
        value["provider"] = {
            "name": "example",
            "metadata": {"execution_profile": "unsupported"},
            "actions": [
                {
                    "function_name": "calculate",
                    "parameters": [],
                    "results": [],
                    "pure": False,
                    "authentication": {"alternatives": [{"kind": "secrets"}]},
                    "credential_scopes": ["test"],
                    "delivery_semantics": "at_most_once",
                    "open_results": True,
                }
            ],
        }
    return value


class SourceTests(unittest.TestCase):
    def test_signatures_defaults_nested_types_and_policy(self):
        source = '''
from typing import TypedDict, NotRequired, Literal
from runinator_sdk import Context, action
class Answer(TypedDict):
    total: int
    notes: NotRequired[list[str]]
@action
def calculate(context: Context, values: list[int], mode: Literal['fast', 'safe'] = 'safe') -> Answer:
    """Calculate totals."""
    raise RuntimeError('never execute')
'''
        original = manifest()
        result = describe_source({"actions.py": source}, original)
        export = result["exports"][0]
        self.assertEqual(
            export["input"][0]["type"], {"type": "array", "items": {"type": "integer"}}
        )
        self.assertEqual(export["input"][1]["default_value"], "safe")
        self.assertEqual(export["output"][1]["type"]["type"], "array")
        self.assertEqual(export["description"], "Calculate totals.")
        contract = result["provider"]["actions"][0]
        self.assertEqual(contract["parameters"], export["input"])
        self.assertEqual(contract["credential_scopes"], ["test"])
        self.assertEqual(
            contract["authentication"], original["provider"]["actions"][0]["authentication"]
        )
        self.assertEqual(contract["delivery_semantics"], "at_most_once")
        self.assertEqual(export["limits"], original["exports"][0]["limits"])
        self.assertEqual(original, manifest())

    def test_local_types_imports_and_scalar_results(self):
        result = describe_source(
            {
                "actions.py": "from shapes import Settings\ndef calculate(settings: Settings) -> int: pass",
                "shapes.py": 'from dataclasses import dataclass\nfrom enum import Enum\nclass Mode(Enum):\n    SAFE = "safe"\n@dataclass\nclass Settings:\n    mode: Mode\n    count: int = 2',
            },
            manifest(False),
        )
        fields = result["exports"][0]["input"][0]["type"]["fields"]
        self.assertFalse(fields["count"]["required"])
        self.assertEqual(fields["mode"]["ty"]["values"], ["safe"])
        self.assertEqual(
            result["exports"][0]["output"], [{"name": "result", "type": {"type": "integer"}}]
        )
        self.assertEqual(result["provider"]["name"], "packages.tests.example")

    def test_new_removed_actions_and_async(self):
        result = describe_source(
            {
                "actions.py": "from runinator_sdk import action\n@action\nasync def replacement(value: str) -> None: pass"
            },
            manifest(),
        )
        self.assertEqual([item["name"] for item in result["exports"]], ["replacement"])
        self.assertEqual(result["exports"][0]["output"], [])
        self.assertEqual(result["provider"]["actions"][0]["function_name"], "replacement")

    def test_never_executes_source_decorators_annotations_or_defaults(self):
        with tempfile.TemporaryDirectory() as directory:
            sentinel = Path(directory, "executed")
            prefix = f"from pathlib import Path\nPath({str(sentinel)!r}).touch()\n"
            result = describe_source(
                {"actions.py": prefix + "def calculate(value: int) -> int: pass"}, manifest()
            )
            self.assertEqual(result["exports"][0]["input"][0]["name"], "value")
            self.assertFalse(sentinel.exists())
            for signature in ("value: dangerous()", "value: int = dangerous()", "value"):
                with self.assertRaises((ValueError, TypeError)):
                    describe_source(
                        {"actions.py": prefix + f"def calculate({signature}) -> int: pass"},
                        manifest(),
                    )
            self.assertFalse(sentinel.exists())

    def test_runtime_matches_regeneration_for_plain_and_explicit_typed_handlers(self):
        def plain(value: int = 41) -> int:
            return value + 1

        explicit = action(
            plain,
            metadata={
                "function_name": "answer",
                "parameters": [],
                "results": [],
                "credential_scopes": ["preserved"],
            },
        )
        self.assertEqual(explicit.__runinator_action__["parameters"][0]["default_value"], 41)
        self.assertEqual(explicit.__runinator_action__["credential_scopes"], ["preserved"])
        self.assertEqual(invoke(explicit, {"input": {}, "context": {}}), {"result": 42})

        def undecorated(value: int = 41) -> int:
            return value + 1

        self.assertEqual(invoke(undecorated, {"input": {}, "context": {}}), {"result": 42})

    def test_renamed_handler_preserves_explicit_export_policy_and_limits(self):
        result = describe_source(
            {
                "actions.py": "from runinator_sdk import action as export\n@export(metadata=_actions['calculate'])\ndef renamed(value: int) -> int: pass"
            },
            manifest(),
        )
        self.assertEqual(result["exports"][0]["handler"], "actions.renamed")
        self.assertEqual(result["exports"][0]["name"], "calculate")
        self.assertEqual(result["exports"][0]["limits"], {"timeout_secs": 12})
        self.assertEqual(
            result["provider"]["actions"][0]["authentication"],
            manifest()["provider"]["actions"][0]["authentication"],
        )

    def test_function_only_package_keeps_decorator_authentication(self):
        result = describe_source(
            {
                "actions.py": "from runinator_sdk import action\n@action(authentication={'alternatives': [{'kind': 'execution_profile'}]}, credential_scopes=['function.read'])\ndef calculate(value: int) -> int: pass"
            },
            manifest(False),
        )
        provider = result["provider"]
        self.assertEqual(provider["metadata"]["credential_scopes"], ["function.read"])
        self.assertEqual(provider["metadata"]["execution_profile"], "in_process")
        self.assertEqual(
            provider["actions"][0]["authentication"]["alternatives"][0]["kind"], "execution_profile"
        )

    def test_signature_updates_preserve_secret_injections_and_field_presentation(self):
        original = manifest()
        contract = original["provider"]["actions"][0]
        contract["parameters"] = [
            {
                "name": "token",
                "type": {"type": "any"},
                "required": False,
                "default_value": "old",
                "secret": True,
                "label": "Access token",
                "description": "Private token",
                "credential_injections": [{"kind": "environment", "name": "TOKEN"}],
            }
        ]
        contract["results"] = [{"name": "result", "type": {"type": "any"}, "label": "Response"}]
        result = describe_source({"actions.py": "def calculate(token: str) -> str: pass"}, original)
        parameter = result["exports"][0]["input"][0]
        self.assertTrue(parameter["secret"])
        self.assertTrue(parameter["required"])
        self.assertNotIn("default_value", parameter)
        self.assertEqual(parameter["type"], {"type": "string"})
        self.assertEqual(
            parameter["credential_injections"], contract["parameters"][0]["credential_injections"]
        )
        self.assertEqual(result["exports"][0]["output"][0]["label"], "Response")

    def test_invalid_sources_fail(self):
        for sources in (
            {},
            {"actions.py": "invalid syntax!"},
            {"actions.py": "def calculate(value: External) -> None: pass"},
            {"actions.py": "def calculate(value: int): pass"},
            {"actions.py": "def calculate(value: int, /) -> int: pass"},
            {"actions.py": "def calculate(**kwargs) -> int: pass"},
        ):
            with self.assertRaises((ValueError, TypeError, SyntaxError)):
                describe_source(sources, manifest())

    def test_all_migrated_builtin_contracts_are_preserved(self):
        root = Path(__file__).resolve().parents[3] / "packages" / "builtin"
        count = 0
        for path in root.glob("*/runinator-package.json"):
            value = json.loads(path.read_text())
            if not value["runtime"]["runtime"].startswith("python"):
                continue
            sources = {
                str(item.relative_to(path.parent)): item.read_text()
                for item in path.parent.rglob("*.py")
            }
            result = describe_source(sources, value)
            self.assertEqual(
                {item["name"]: item for item in result["exports"]},
                {item["name"]: item for item in value["exports"]},
                path.parent.name,
            )
            self.assertEqual(
                {item["function_name"]: item for item in result["provider"]["actions"]},
                {item["function_name"]: item for item in value["provider"]["actions"]},
                path.parent.name,
            )
            count += 1
        self.assertEqual(count, 10)

    def test_builtin_signatures_replace_stale_schemas_without_variadic_exports(self):
        root = Path(__file__).resolve().parents[3] / "packages" / "builtin"
        count = 0
        for path in root.glob("*/runinator-package.json"):
            original = json.loads(path.read_text())
            if not original["runtime"]["runtime"].startswith("python"):
                continue
            sources = {
                str(item.relative_to(path.parent)): item.read_text()
                for item in path.parent.rglob("*.py")
            }
            tree = ast.parse(sources["actions.py"])
            functions = [node for node in tree.body if isinstance(node, ast.FunctionDef)]
            self.assertEqual(len(functions), len(original["exports"]))
            for function in functions:
                self.assertIsNone(function.args.vararg)
                self.assertIsNone(function.args.kwarg)
                self.assertIsNotNone(function.returns)
            stale = json.loads(json.dumps(original))
            for item in stale["exports"]:
                for field in item["input"] + item["output"]:
                    field["type"] = {"type": "null"}
            for item in stale["provider"]["actions"]:
                for field in item["parameters"] + item["results"]:
                    field["type"] = {"type": "null"}
            regenerated = describe_source(sources, stale)
            self.assertEqual(
                {item["name"]: item for item in regenerated["exports"]},
                {item["name"]: item for item in original["exports"]},
                path.parent.name,
            )
            self.assertEqual(
                {item["function_name"]: item for item in regenerated["provider"]["actions"]},
                {item["function_name"]: item for item in original["provider"]["actions"]},
                path.parent.name,
            )
            count += len(functions)
        self.assertEqual(count, 55)


if __name__ == "__main__":
    unittest.main()
