//! the python runtime adapter.

use super::RuntimeAdapter;

pub struct Python;

impl RuntimeAdapter for Python {
    fn stage(
        &self,
        _: &std::path::Path,
        _: &str,
        directory: &std::path::Path,
        _: &str,
    ) -> Result<(), runinator_platform::errors::SendableError> {
        std::fs::write(directory.join(self.shim_filename()), self.shim_source())
            .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
        for (name, bytes) in runinator_package_sdk::PYTHON_FILES {
            let path = directory.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
            }
            std::fs::write(path, bytes)
                .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
        }
        Ok(())
    }

    fn family(&self) -> &'static str {
        "python"
    }

    fn default_image(&self, version: &str) -> String {
        let version = if version.is_empty() {
            "3.14.7"
        } else {
            version
        };
        format!("python:{version}-slim")
    }

    fn shim_filename(&self) -> &'static str {
        "_runinator_shim.py"
    }

    fn shim_source(&self) -> &'static str {
        SHIM
    }

    fn command(&self, runtime_dir: &str) -> Vec<String> {
        vec![
            "python".into(),
            "-B".into(),
            format!("{runtime_dir}/_runinator_shim.py"),
        ]
    }
}

// `-B` above and `sys.dont_write_bytecode` here are the same decision from both sides: the package
// is mounted read-only, so a runtime that tried to write `__pycache__` beside the source would fail
// on its first import.
const SHIM: &str = r#"""" Loads and calls one code package export. """
import importlib
import json
import os
import sys
import traceback

sys.dont_write_bytecode = True


def main() -> int:
    package_path = os.environ["RUNINATOR_PACKAGE"]
    handler = os.environ["RUNINATOR_HANDLER"]
    input_path = os.environ["RUNINATOR_INPUT"]
    output_path = os.environ["RUNINATOR_OUTPUT"]

    # the package is the import root, and it goes first: a package shipping its own `json.py` must
    # shadow the stdlib for its own code, exactly as it would when run directly.
    sys.path.insert(0, package_path)

    with open(input_path, "r", encoding="utf-8") as handle:
        payload = json.load(handle)
    if payload.get("protocol") != 1 or payload.get("kind") != "invoke":
        raise ValueError("unsupported invocation protocol")

    if "." not in handler:
        raise ValueError("handler must be '<module>.<function>', got %r" % handler)
    module_name, _, function_name = handler.rpartition(".")
    module = importlib.import_module(module_name)
    function = getattr(module, function_name, None)
    if function is None:
        raise AttributeError("module %r has no export %r" % (module_name, function_name))

    arguments = payload.get("input") or {}
    if not isinstance(arguments, dict):
        raise TypeError("input must be an object, got %s" % type(arguments).__name__)

    sys.path.insert(0, os.path.dirname(__file__))
    from runinator_sdk import invoke, ProviderError
    result = invoke(function, payload)
    try:
        encoded = json.dumps(result, allow_nan=False)
    except (ValueError, TypeError) as error:
        raise ProviderError("FUNC007", "packages.invalid_output", str(error)) from error
    with open(output_path, "w", encoding="utf-8") as handle:
        handle.write(encoded)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as error:
        # the traceback goes to stderr, which the runner captures as the failure detail; the exit
        # code is what the provider actually branches on.
        report = {"protocol": 1, "kind": "error", "code": getattr(error, "code", "FUNC004"), "key": getattr(error, "key", "packages.reported_error"), "message": str(error)[:8192]}
        error_path = os.path.join(os.path.dirname(os.environ["RUNINATOR_OUTPUT"]), "error.json")
        temporary = error_path + ".partial"
        with open(temporary, "w", encoding="utf-8") as handle:
            json.dump(report, handle, allow_nan=False, ensure_ascii=False)
        os.replace(temporary, error_path)
        traceback.print_exc()
        sys.exit(1)
"#;
