"""Typed actions and invocation-scoped services for Runinator code packages."""

from __future__ import annotations

import asyncio
import dataclasses
import enum
import functools
import inspect
import json
import sys
import time
import types
import typing
from pathlib import Path
from .services import InvocationRequest, ProcessResult

PROTOCOL_VERSION = 1


def native_type(annotation):
    origin, arguments = typing.get_origin(annotation), typing.get_args(annotation)
    if origin in (typing.Annotated, typing.Required, typing.NotRequired):
        return native_type(arguments[0])
    primitives = {
        str: "string",
        int: "integer",
        float: "number",
        bool: "boolean",
        type(None): "null",
        typing.Any: "any",
    }
    if annotation in primitives:
        return {"type": primitives[annotation]}
    if origin in (typing.Union, types.UnionType):
        return {"type": "union", "variants": [native_type(item) for item in arguments]}
    if origin is typing.Literal:
        return {"type": "enum", "values": list(arguments)}
    if origin in (list, tuple):
        if not arguments or (
            origin is tuple and (len(arguments) != 2 or arguments[1] is not Ellipsis)
        ):
            raise TypeError(
                "array annotations require one element type; tuples require tuple[T, ...]"
            )
        return {"type": "array", "items": native_type(arguments[0])}
    if origin is dict and arguments[0] is str:
        return {"type": "map", "values": native_type(arguments[1])}
    if inspect.isclass(annotation) and issubclass(annotation, enum.Enum):
        return {"type": "enum", "values": [item.value for item in annotation]}
    if dataclasses.is_dataclass(annotation) or typing.is_typeddict(annotation):
        hints = typing.get_type_hints(annotation, include_extras=True)
        required = getattr(annotation, "__required_keys__", set(hints))
        if dataclasses.is_dataclass(annotation):
            required = {
                field.name
                for field in dataclasses.fields(annotation)
                if field.default is dataclasses.MISSING
                and field.default_factory is dataclasses.MISSING
            }
        result = {
            "type": "struct",
            "fields": {
                name: {"ty": native_type(value), "required": name in required}
                for name, value in hints.items()
            },
        }
        if typing.is_typeddict(annotation) and hasattr(annotation, "__extra_items__"):
            result["additional"] = native_type(annotation.__extra_items__)
        return result
    raise TypeError(f"unsupported annotation {annotation!r}; declare an explicit action schema")


def action(
    function=None,
    *,
    metadata=None,
    authentication=None,
    credential_scopes=(),
    delivery_semantics="at_least_once",
    open_results=False,
    error_handler=None,
):
    """Export a callable; context arguments are supplied by the runtime."""

    def decorate(fn):
        signature = inspect.signature(fn)
        typed = signature.return_annotation is not inspect.Signature.empty and all(
            parameter.annotation is not inspect.Parameter.empty
            and parameter.kind not in (parameter.VAR_POSITIONAL, parameter.VAR_KEYWORD)
            for parameter in signature.parameters.values()
        )
        if metadata is None or typed:
            hints = typing.get_type_hints(fn, include_extras=True)
            parameters = []
            for name, parameter in inspect.signature(fn).parameters.items():
                if parameter.kind is parameter.POSITIONAL_ONLY:
                    raise TypeError(f"{fn.__name__}.{name} must accept keyword arguments")
                if hints.get(name) is Context:
                    continue
                if parameter.kind in (parameter.VAR_POSITIONAL, parameter.VAR_KEYWORD):
                    raise TypeError("variadic exports require an explicit action schema")
                if name not in hints:
                    raise TypeError(f"{fn.__name__}.{name} requires a type annotation")
                item = {
                    "name": _parameter_name(name, hints[name]),
                    "type": native_type(hints[name]),
                    "required": parameter.default is inspect.Parameter.empty,
                }
                if parameter.default is not inspect.Parameter.empty:
                    json.dumps(parameter.default, allow_nan=False)
                    item["default_value"] = parameter.default
                parameters.append(item)
            if len({item["name"] for item in parameters}) != len(parameters):
                raise TypeError("exported parameter names must be unique")
            returns = hints.get("return", type(None))
            results = []
            if typing.is_typeddict(returns) or dataclasses.is_dataclass(returns):
                results = [
                    {"name": name, "type": native_type(value)}
                    for name, value in typing.get_type_hints(returns).items()
                ]
            elif returns is not type(None):
                results = [{"name": "result", "type": native_type(returns)}]
                fn.__runinator_result_field__ = True
            else:
                fn.__runinator_void__ = True
            declared = {
                "function_name": fn.__name__,
                "description": inspect.getdoc(fn),
                "parameters": parameters,
                "results": results,
                "pure": False,
                "credential_scopes": list(credential_scopes),
                "delivery_semantics": delivery_semantics,
                "open_results": open_results,
            }
            if authentication is not None:
                declared["authentication"] = authentication
            declared = _merge_action_schema(declared, metadata or {})
        else:
            declared = dict(metadata)
        if error_handler is not None:
            original = fn

            @functools.wraps(original)
            def fn(*args, **kwargs):
                try:
                    return original(*args, **kwargs)
                except Exception as error:
                    translated = error_handler(error)
                    if translated is None or translated is error:
                        raise
                    raise translated from error

        fn.__runinator_action__ = declared
        return fn

    return decorate(function) if function is not None else decorate


def _parameter_name(name, annotation):
    """Annotated[T, {\"name\": \"from\"}] preserves wire names that are Python keywords."""
    if typing.get_origin(annotation) is not typing.Annotated:
        return name
    aliases = [
        item["name"]
        for item in typing.get_args(annotation)[1:]
        if isinstance(item, dict) and "name" in item
    ]
    if not aliases:
        return name
    if (
        len(aliases) != 1
        or not isinstance(aliases[0], str)
        or not aliases[0]
        or aliases[0] == "context"
    ):
        raise TypeError("parameter aliases require one nonempty name other than context")
    return aliases[0]


def _merge_action_schema(inferred, metadata):
    """Preserve per-field presentation and credential policy while replacing signature types."""
    result = {**inferred, **metadata, "description": inferred.get("description")}
    for key, policy in (
        ("parameters", ("label", "description", "secret", "credential_injections")),
        ("results", ("label", "description")),
    ):
        previous = {item["name"]: item for item in metadata.get(key, [])}
        result[key] = [
            {
                **{
                    name: value
                    for name, value in previous.get(item["name"], {}).items()
                    if name in policy
                },
                **item,
            }
            for item in inferred[key]
        ]
    return result


def describe(module, *, name, namespace, runtime=None, provider_name=None, provider_runtime=None):
    """Compile decorated exports into a manifest.

    Explicit execution-profile alternatives infer in-process support, and action credential
    scopes become the provider's scope union. ``provider_runtime`` overrides that inference.
    """
    actions, exports = [], []
    for symbol, fn in sorted(vars(module).items()):
        metadata = getattr(fn, "__runinator_action__", None)
        if metadata is None:
            continue
        actions.append(metadata)
        exports.append(
            {
                "name": metadata["function_name"],
                "handler": f"{module.__name__}.{symbol}",
                "description": metadata.get("description"),
                "input": metadata.get("parameters", []),
                "output": metadata.get("results", []),
            }
        )
    if not exports:
        raise ValueError("module has no exported actions")
    provider = _provider_contract(
        actions,
        name=name,
        namespace=namespace,
        provider_name=provider_name,
        provider_runtime=provider_runtime,
    )
    return {
        "name": name,
        "namespace": namespace,
        "runtime": runtime or {"runtime": "python3.14.7", "execution": "host"},
        "exports": exports,
        "provider": provider,
        "alias": "latest",
    }


def _provider_contract(actions, *, name, namespace, provider_name=None, provider_runtime=None):
    provider = {"name": provider_name or f"packages.{namespace}.{name}", "actions": actions}
    provider["metadata"] = (
        provider_runtime
        if provider_runtime is not None
        else {
            "credential_scopes": sorted(
                {scope for metadata in actions for scope in metadata.get("credential_scopes", [])}
            ),
            "execution_profile": "in_process"
            if any(
                isinstance(alternative, dict) and alternative.get("kind") == "execution_profile"
                for metadata in actions
                for alternative in (metadata.get("authentication") or {}).get("alternatives", [])
            )
            else "unsupported",
        }
    )
    return provider


@dataclasses.dataclass(frozen=True)
class Context:
    request: InvocationRequest
    _started: float = dataclasses.field(default_factory=time.monotonic)

    @property
    def workspace(self) -> str | None:
        return self.request.get("workspace_path")

    @property
    def idempotency_key(self) -> str | None:
        return self.request.get("idempotency_key")

    @property
    def deadline_seconds(self) -> float:
        remaining = self.request["timeout_secs"] - (time.monotonic() - self._started)
        if remaining <= 0:
            raise InvocationTimeout("invocation deadline expired")
        return remaining

    def checkpoint(self) -> None:
        events = self.request.get("events_jsonl_path")
        if events and Path(events).with_name("cancel.signal").exists():
            raise InvocationCanceled("invocation canceled")
        _ = self.deadline_seconds

    def operation_key(self, explicit: str | None = None) -> str:
        key = explicit if explicit is not None else self.idempotency_key
        if not isinstance(key, str) or not key.strip():
            raise ValueError("an operation key or invocation idempotency key is required")
        return key

    def message(self, text: str) -> None:
        self.emit({"type": "message", "message": text})

    def emit(self, event):
        sys.stdout.write(
            json.dumps(
                {"protocol": PROTOCOL_VERSION, "kind": "event", "event": event}, allow_nan=False
            )
            + "\n"
        )
        sys.stdout.flush()

    def progress(self, kind: str, payload=None) -> None:
        self.emit({"type": "progress", "kind": kind, "payload": payload})

    def artifact(self, name: str, content: str | bytes, mime_type: str = "application/octet-stream", metadata=None) -> str:
        root = Path(self.request["artifact_dir"])
        if (
            not name
            or name in (".", "..")
            or any(character in name for character in ("/", "\\", "\0"))
            or Path(name).name != name
        ):
            raise ValueError("artifact name must be a filename")
        root.mkdir(parents=True, exist_ok=True)
        path = root / name
        self.checkpoint()
        with path.open("xb") as file:
            file.write(content.encode() if isinstance(content, str) else content)
        self.emit(
            {
                "type": "artifact",
                "name": name,
                "mime_type": mime_type,
                "size_bytes": path.stat().st_size,
                "uri": str(path),
                "metadata": metadata or {},
            }
        )
        return str(path)

    def exec(self, argv: typing.Sequence[str], cwd: str | None = None, *, environment: dict[str, str] | None = None, remove_environment: typing.Sequence[str] = ()) -> ProcessResult:
        import time
        import uuid

        request_id = uuid.uuid4().hex
        response = Path(self.request["events_jsonl_path"]).parent / f"host-{request_id}.json"
        self.checkpoint()
        sys.stdout.write(
            json.dumps(
                {
                    "protocol": PROTOCOL_VERSION,
                    "kind": "host_request",
                    "id": request_id,
                    "service": "process",
                    "argv": list(argv),
                    "cwd": cwd,
                    "environment": dict(environment or {}),
                    "remove_environment": list(remove_environment),
                },
                allow_nan=False,
            )
            + "\n"
        )
        sys.stdout.flush()
        deadline = time.monotonic() + self.deadline_seconds
        while not response.exists():
            if response.with_name("cancel.signal").exists():
                raise InterruptedError("invocation canceled")
            if time.monotonic() >= deadline:
                raise TimeoutError("host process deadline expired")
            time.sleep(0.02)
        with response.open("rb") as handle:
            encoded = handle.read(8 * 1024 * 1024 + 1)
        if len(encoded) > 8 * 1024 * 1024:
            raise ValueError("host response exceeded 8 MiB")
        data = json.loads(encoded)
        response.unlink()
        if (
            data.get("protocol") != PROTOCOL_VERSION
            or data.get("id") != request_id
            or data.get("kind") != "host_response"
        ):
            raise ValueError("invalid host response frame")
        if "error" in data:
            raise RuntimeError(data["error"])
        return data["result"]


def invoke(fn, payload):
    if (
        not hasattr(fn, "__runinator_action__")
        and inspect.signature(fn).return_annotation is not inspect.Signature.empty
    ):
        fn = action(fn)
    args = dict(payload.get("input") or {})
    hints = typing.get_type_hints(fn, include_extras=True)
    for parameter in getattr(fn, "__runinator_action__", {}).get("parameters", []):
        if "default_value" in parameter:
            args.setdefault(parameter["name"], parameter["default_value"])
    for name, annotation in hints.items():
        if annotation is Context:
            args[name] = Context(payload["context"]["request"])
        elif name != "return":
            wire_name = _parameter_name(name, annotation)
            if wire_name in args:
                try:
                    args[name] = _argument(annotation, args.pop(wire_name))
                except (TypeError, ValueError, KeyError) as error:
                    raise ProviderError("FUNC001", "packages.invalid_request", str(error)) from error
    try:
        inspect.signature(fn).bind(**args)
    except TypeError as error:
        raise ProviderError("FUNC001", "packages.invalid_request", str(error)) from error
    result = fn(**args)
    if inspect.isawaitable(result):
        result = asyncio.run(result)
    returns = hints.get("return")
    if returns is not None and not _matches(returns, _result(result)):
        raise ProviderError("FUNC007", "packages.invalid_output", "result does not match its annotated type")
    if getattr(fn, "__runinator_result_field__", False):
        return {"result": _result(result)}
    if getattr(fn, "__runinator_void__", False):
        return {}
    return _result(result)


def _argument(annotation, value):
    origin, arguments = typing.get_origin(annotation), typing.get_args(annotation)
    if origin in (typing.Annotated, typing.Required, typing.NotRequired):
        return _argument(arguments[0], value)
    if origin in (typing.Union, types.UnionType):
        if value is None and type(None) in arguments:
            return None
        candidate = next((item for item in arguments if _matches(item, value)), None)
        if candidate is None:
            raise TypeError("value does not match any annotated union variant")
        return _argument(candidate, value)
    if not _matches(annotation, value):
        raise TypeError(f"value does not match annotated type {annotation!r}")
    if dataclasses.is_dataclass(annotation):
        hints = typing.get_type_hints(annotation)
        return annotation(**{name: _argument(hints[name], item) for name, item in value.items()})
    if typing.is_typeddict(annotation):
        hints = typing.get_type_hints(annotation)
        extra = getattr(annotation, "__extra_items__", None)
        if extra is None:
            return {name: _argument(hints[name], item) for name, item in value.items()}
        return {name: _argument(hints.get(name, extra), item) for name, item in value.items()}
    if inspect.isclass(annotation) and issubclass(annotation, enum.Enum):
        return annotation(value)
    if origin in (list, tuple):
        converted = [_argument(arguments[0], item) for item in value]
        return tuple(converted) if origin is tuple else converted
    if origin is dict:
        return {name: _argument(arguments[1], item) for name, item in value.items()}
    return value


def _matches(annotation, value):
    origin, arguments = typing.get_origin(annotation), typing.get_args(annotation)
    if annotation is typing.Any:
        return True
    if origin in (typing.Annotated, typing.Required, typing.NotRequired):
        return _matches(arguments[0], value)
    if origin in (typing.Union, types.UnionType):
        return any(_matches(item, value) for item in arguments)
    if origin is typing.Literal:
        return any(type(value) is type(item) and value == item for item in arguments)
    if annotation in (str, int, float, bool, type(None)):
        return type(value) is annotation or annotation is float and type(value) is int
    if origin in (list, tuple):
        return isinstance(value, list) and all(_matches(arguments[0], item) for item in value)
    if origin is dict:
        return isinstance(value, dict) and all(
            isinstance(name, str) and _matches(arguments[1], item) for name, item in value.items()
        )
    if dataclasses.is_dataclass(annotation) or typing.is_typeddict(annotation):
        if not isinstance(value, dict):
            return False
        schema = native_type(annotation)
        fields = schema["fields"]
        hints = typing.get_type_hints(annotation)
        return all(name in value for name, field in fields.items() if field["required"]) and all(
            (name in hints and _matches(hints[name], item))
            or (
                name not in hints
                and "additional" in schema
                and _matches(annotation.__extra_items__, item)
            )
            for name, item in value.items()
        )
    if inspect.isclass(annotation) and issubclass(annotation, enum.Enum):
        return any(type(value) is type(item.value) and value == item.value for item in annotation)
    return False


def _result(value):
    if dataclasses.is_dataclass(value):
        return {
            field.name: _result(getattr(value, field.name)) for field in dataclasses.fields(value)
        }
    if isinstance(value, enum.Enum):
        return value.value
    if isinstance(value, dict):
        return {name: _result(item) for name, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [_result(item) for item in value]
    return value


def manifest_actions(module_file):
    """Read explicit schemas from the package's single authoritative manifest."""
    manifest = json.loads(Path(module_file).with_name("runinator-package.json").read_text())
    return {item["function_name"]: item for item in manifest["provider"]["actions"]}


class ProviderError(Exception):
    """A stable numbered domain error transported unchanged by the package runtime."""

    def __init__(self, code, key, message):
        self.code, self.key = code, key
        super().__init__(message)


class InvocationTimeout(ProviderError, TimeoutError):
    def __init__(self, message: str):
        super().__init__("FUNC005", "packages.invocation_timeout", message)


class InvocationCanceled(ProviderError, InterruptedError):
    def __init__(self, message: str):
        super().__init__("FUNC006", "packages.invocation_canceled", message)


@dataclasses.dataclass(frozen=True)
class ErrorDescriptor:
    code: str
    key: str
    summary: str

    def error(self, detail=None):
        return ProviderError(
            self.code, self.key, self.summary if detail is None else f"{self.summary}: {detail}"
        )


def error_dictionary(module_file):
    """Load a package-owned numbered error dictionary."""
    declared = json.loads(Path(module_file).with_name("errors.json").read_text())
    return {name: ErrorDescriptor(*fields) for name, fields in declared.items()}
