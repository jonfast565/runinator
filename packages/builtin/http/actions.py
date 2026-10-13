"""Typed http package API."""

from typing import Any, Literal, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class RequestResult(TypedDict, total=False):
    response: Any


@action(error_handler=errors.translate, metadata=_actions["request"])
def request(
    context: Context,
    *,
    method: Literal["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"] | str,
    url: str,
    headers: dict[str, str] | None = None,
    query: dict[str, str] | None = None,
    body: Any = None,
    body_format: Literal["json", "form", "text", "bytes"] = "json",
    timeout_seconds: int | None = None,
    follow_redirects: bool = False,
    expect_status: list[int] | None = None,
) -> RequestResult:
    """Issue a bounded authenticated HTTP request"""
    return implementation.request(
        context,
        method=method,
        url=url,
        headers=headers,
        query=query,
        body=body,
        body_format=body_format,
        timeout_seconds=timeout_seconds,
        follow_redirects=follow_redirects,
        expect_status=expect_status,
    )
