import importlib.util
import sys
from pathlib import Path

from runinator_sdk import Context

BUILTINS = Path(__file__).resolve().parents[1]


def provider(name):
    spec = importlib.util.spec_from_file_location(
        f"provider_{name}", BUILTINS / name / "implementation.py"
    )
    module = importlib.util.module_from_spec(spec)
    existing = sys.modules.pop("errors", None)
    sys.path.insert(0, str(BUILTINS / name))
    try:
        spec.loader.exec_module(module)
    finally:
        sys.path.pop(0)
        sys.modules.pop("errors", None)
        if existing is not None:
            sys.modules["errors"] = existing
    return module


class RecordingContext(Context):
    def __init__(self, directory=None, **request):
        super().__init__(
            {
                "timeout_secs": 30,
                "events_jsonl_path": "",
                "artifact_dir": str(directory or ""),
                **request,
            }
        )
        object.__setattr__(self, "events", [])

    def emit(self, event):
        self.events.append(event)
