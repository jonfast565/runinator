"""Typed github-cli package API."""

from typing import Any, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class ApiResult(TypedDict, total=False):
    response: Any


class GraphqlResult(TypedDict, total=False):
    response: Any


class RunResult(TypedDict, total=False):
    stdout: str
    stderr: str


@action(error_handler=errors.translate, metadata=_actions["api"])
def api(
    context: Context,
    *,
    endpoint: str,
    method: str = "GET",
    body: Any = None,
    headers: dict[str, str] | None = None,
    hostname: str | None = None,
    paginate: bool = False,
    token: str | None = None,
) -> ApiResult:
    """Call a GitHub REST endpoint through gh"""
    return implementation.api(
        context,
        endpoint=endpoint,
        method=method,
        body=body,
        headers=headers,
        hostname=hostname,
        paginate=paginate,
        token=token,
    )


@action(error_handler=errors.translate, metadata=_actions["graphql"])
def graphql(
    context: Context,
    *,
    query: str,
    variables: dict[str, Any] | None = None,
    hostname: str | None = None,
    token: str | None = None,
) -> GraphqlResult:
    """Call the GitHub GraphQL API through gh"""
    return implementation.graphql(
        context,
        query=query,
        variables=variables,
        hostname=hostname,
        token=token,
    )


@action(error_handler=errors.translate, metadata=_actions["run"])
def run(
    context: Context,
    *,
    args: list[str],
    token: str | None = None,
) -> RunResult:
    """Run an allowlisted GitHub CLI command"""
    return implementation.run(
        context,
        args=args,
        token=token,
    )
