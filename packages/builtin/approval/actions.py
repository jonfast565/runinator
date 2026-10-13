"""Typed approval package API."""

from typing import Any, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class RequestResult(TypedDict, total=False):
    approval_type: str
    prompt: str
    metadata: dict[str, Any]


@action(error_handler=errors.translate, metadata=_actions["request"])
def request(
    context: Context,
    *,
    approval_type: str = "generic",
    prompt: str = "Approval required",
) -> RequestResult:
    """Request manual approval to proceed"""
    return implementation.request(
        context,
        approval_type=approval_type,
        prompt=prompt,
    )
