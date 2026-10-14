"""Typed worker context and host-service results."""
from typing import NotRequired, TypedDict


class InvocationRequest(TypedDict):
    timeout_secs: float
    artifact_dir: str
    events_jsonl_path: str
    workspace_path: NotRequired[str | None]
    idempotency_key: NotRequired[str | None]


class ProcessResult(TypedDict):
    stdout: str
    stderr: str
    status: int
