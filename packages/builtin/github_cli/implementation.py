import json
import uuid
from pathlib import Path

import errors

ALLOWED = {"pr", "issue", "repo", "run", "workflow", "release", "search"}
MAX_OUTPUT_BYTES = 1024 * 1024


def _execute(context, arguments, *, payload=None, hostname=None, token=None):
    if hostname and hostname.strip():
        arguments += ["--hostname", hostname]
    environment = {"GH_PROMPT_DISABLED": "1", "GH_PAGER": "cat", "NO_COLOR": "1"}
    if token is not None:
        environment["GH_TOKEN"] = token

    def execute():
        result = context.exec(
            ["gh", *arguments],
            cwd=context.workspace,
            environment=environment,
            remove_environment=("GH_TOKEN", "GITHUB_TOKEN"),
        )
        if (
            len(result["stdout"].encode()) + len(result["stderr"].encode())
            > MAX_OUTPUT_BYTES
        ):
            raise errors.OUTPUT_TOO_LARGE.error("maximum is 1048576 bytes")
        context.message(f"github cli {arguments[0]} completed")
        return result

    if payload is not None:
        path = (
            Path(context.request["artifact_dir"]).parent
            / f"gh-input-{uuid.uuid4().hex}.json"
        )
        path.write_text(json.dumps(payload))
        arguments += ["--input", str(path)]
        try:
            return execute()
        finally:
            path.unlink(missing_ok=True)
    return execute()


def api(
    context,
    *,
    endpoint,
    method="GET",
    body=None,
    headers=None,
    hostname=None,
    paginate=False,
    token=None,
):
    method = method.strip().upper()
    if method not in {"GET", "POST", "PUT", "PATCH", "DELETE"}:
        raise ValueError(f"unsupported HTTP method {method}")
    arguments = ["api", endpoint, "--method", method]
    for name, value in (headers or {}).items():
        arguments += ["--header", f"{name}: {value}"]
    if paginate:
        arguments += ["--paginate", "--slurp"]
    result = _execute(context, arguments, payload=body, hostname=hostname, token=token)
    return {
        "response": json.loads(result["stdout"]) if result["stdout"].strip() else None
    }


def graphql(context, *, query, variables=None, hostname=None, token=None):
    result = _execute(
        context,
        ["api", "graphql"],
        payload={"query": query, "variables": variables or {}},
        hostname=hostname,
        token=token,
    )
    return {
        "response": json.loads(result["stdout"]) if result["stdout"].strip() else None
    }


def run(context, *, args, token=None):
    if not args or args[0] not in ALLOWED:
        raise errors.COMMAND_REJECTED.error()
    result = _execute(context, list(args), token=token)
    return {"stdout": result["stdout"], "stderr": result["stderr"]}
