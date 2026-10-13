import dataclasses
import enum
import io
import json
import tempfile
import types
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from typing import Annotated, Any, Literal, NotRequired, TypedDict

from runinator_sdk import (
    Context,
    ErrorDescriptor,
    ProviderError,
    action,
    describe,
    invoke,
    native_type,
)


class Mode(enum.Enum):
    FAST = "fast"
    SAFE = "safe"


@dataclasses.dataclass
class Settings:
    mode: Mode
    count: int = 2


class Answer(TypedDict):
    total: int
    notes: NotRequired[str]


class OpenAnswer(TypedDict):
    __extra_items__ = Any
    total: int


class SdkTests(unittest.TestCase):
    def test_open_typed_record_preserves_extra_argument_and_result_fields(self):
        @action(open_results=True)
        def echo(value: OpenAnswer | None = None) -> OpenAnswer:
            return value or {"total": 0}

        self.assertEqual(native_type(OpenAnswer)["additional"], {"type": "any"})
        value = {"total": 42, "extra": {"nested": True}}
        self.assertEqual(invoke(echo, {"input": {"value": value}}), value)

    def test_keyword_parameter_alias_regenerates_and_invokes(self):
        @action
        def send(from_: Annotated[str | None, {"name": "from"}] = None) -> str:
            return from_ or "default"

        self.assertEqual(send.__runinator_action__["parameters"][0]["name"], "from")
        self.assertEqual(invoke(send, {"input": {"from": "sender"}}), {"result": "sender"})
        self.assertEqual(invoke(send, {}), {"result": "default"})
        with self.assertRaises(TypeError):

            @action
            def duplicate(value: Annotated[str, {"name": "other"}], other: str) -> None:
                pass

    def test_describe_struct_defaults_and_authentication(self):
        @action(
            authentication={
                "required": True,
                "alternatives": [{"kind": "secrets", "parameters": ["token"]}],
                "allow_multiple": False,
            },
            credential_scopes=["github"],
        )
        def calculate(context: Context, settings: Settings, extra: int = 3) -> Answer:
            """Calculate with the supplied settings."""
            return {"total": settings.count + extra}

        manifest = describe(
            types.SimpleNamespace(calculate=calculate, __name__="actions"),
            name="sample",
            namespace="test",
        )
        export = manifest["exports"][0]
        self.assertEqual(export["handler"], "actions.calculate")
        parameters = export["input"]
        self.assertEqual([parameter["name"] for parameter in parameters], ["settings", "extra"])
        self.assertFalse(parameters[0]["type"]["fields"]["count"]["required"])
        self.assertEqual(
            parameters[0]["type"]["fields"]["mode"]["ty"],
            {"type": "enum", "values": ["fast", "safe"]},
        )
        self.assertEqual(parameters[1]["default_value"], 3)
        self.assertEqual(manifest["provider"]["actions"][0]["credential_scopes"], ["github"])
        self.assertEqual(
            manifest["provider"]["metadata"],
            {"credential_scopes": ["github"], "execution_profile": "unsupported"},
        )
        self.assertEqual(
            invoke(
                calculate,
                {
                    "input": {"settings": {"mode": "safe"}},
                    "context": {"request": {"timeout_secs": 5}},
                },
            ),
            {"total": 5},
        )

    def test_profile_support_requires_explicit_auth_and_runtime_override_is_authoritative(self):
        @action(
            authentication={
                "required": True,
                "alternatives": [{"kind": "execution_profile"}],
                "allow_multiple": False,
            },
            credential_scopes=["github", "shared", "github"],
        )
        def profiled() -> None:
            return None

        @action(credential_scopes=["shared", "jira"])
        def other() -> None:
            return None

        module = types.SimpleNamespace(profiled=profiled, other=other, __name__="actions")
        manifest = describe(module, name="sample", namespace="test")
        self.assertEqual(
            manifest["provider"]["metadata"],
            {
                "credential_scopes": ["github", "jira", "shared"],
                "execution_profile": "in_process",
            },
        )
        self.assertNotIn("authentication", manifest["provider"]["actions"][0])

        override = {"credential_scopes": ["explicit"], "execution_profile": "unsupported"}
        manifest = describe(module, name="sample", namespace="test", provider_runtime=override)
        self.assertEqual(manifest["provider"]["metadata"], override)

        other.__runinator_action__["authentication"] = None
        manifest = describe(
            types.SimpleNamespace(other=other, __name__="actions"), name="sample", namespace="test"
        )
        self.assertEqual(manifest["provider"]["metadata"]["execution_profile"], "unsupported")

    def test_invoke_async_scalar_enum_and_void(self):
        @action
        async def selected(mode: Mode) -> Mode:
            return mode

        @action
        def ignored() -> None:
            return None

        self.assertEqual(invoke(selected, {"input": {"mode": "fast"}}), {"result": "fast"})
        self.assertEqual(invoke(ignored, {}), {})

    def test_union_dataclass_literal_and_nested_argument_conversion(self):
        @action
        def names(value: str | Settings) -> list[str]:
            return [value] if isinstance(value, str) else [value.mode.value]

        self.assertEqual(
            invoke(names, {"input": {"value": {"mode": "safe", "count": 4}}}), {"result": ["safe"]}
        )
        self.assertEqual(native_type(Literal["a", "b"]), {"type": "enum", "values": ["a", "b"]})
        self.assertFalse(native_type(Answer)["fields"]["notes"]["required"])

    def test_unsupported_variadic_and_tuple_schemas_fail_during_describe(self):
        with self.assertRaises(TypeError):

            @action
            def no_schema(**values):
                return values

        with self.assertRaises(TypeError):
            native_type(tuple[int, str])

    def test_host_request_environment_and_response_validation(self):
        with tempfile.TemporaryDirectory() as directory:
            context = Context(
                {"timeout_secs": 5, "events_jsonl_path": str(Path(directory) / "events.jsonl")}
            )
            frames = []

            class Transport(io.StringIO):
                def write(self, data):
                    frame = json.loads(data)
                    frames.append(frame)
                    response = {
                        "protocol": 1,
                        "kind": "host_response",
                        "id": frame["id"],
                        "result": {"stdout": "done", "stderr": "", "status": 0},
                    }
                    Path(directory, f"host-{frame['id']}.json").write_text(json.dumps(response))
                    return len(data)

            with redirect_stdout(Transport()):
                result = context.exec(
                    ["gh", "pr", "list"],
                    environment={"GH_PROMPT_DISABLED": "1"},
                    remove_environment=["GH_TOKEN"],
                )
            self.assertEqual(result["stdout"], "done")
            self.assertEqual(frames[0]["environment"], {"GH_PROMPT_DISABLED": "1"})
            self.assertEqual(frames[0]["remove_environment"], ["GH_TOKEN"])
            self.assertFalse(list(Path(directory).glob("host-*.json")))

    def test_explicit_error_boundary_preserves_domain_codes(self):
        descriptor = ErrorDescriptor("TEST001", "test.failed", "Test failed")

        @action(error_handler=lambda error: descriptor.error(error))
        def failed() -> None:
            raise ValueError("fixture detail")

        with self.assertRaises(ProviderError) as raised:
            invoke(failed, {})
        self.assertEqual(raised.exception.code, "TEST001")
        self.assertEqual(raised.exception.key, "test.failed")
        self.assertIn("fixture detail", str(raised.exception))

    def test_artifact_filenames_cancel_and_finite_event_frames(self):
        with tempfile.TemporaryDirectory() as directory:
            context = Context(
                {
                    "timeout_secs": 5,
                    "artifact_dir": directory,
                    "events_jsonl_path": str(Path(directory) / "events.jsonl"),
                }
            )
            for name in ("", ".", "..", "../bad", "sub\\bad"):
                with self.assertRaises(ValueError):
                    context.artifact(name, b"bytes")
            with self.assertRaises(ValueError), redirect_stdout(io.StringIO()):
                context.emit({"type": "progress", "payload": float("nan")})
            Path(directory, "cancel.signal").touch()
            with self.assertRaises(InterruptedError):
                context.checkpoint()


if __name__ == "__main__":
    unittest.main()
