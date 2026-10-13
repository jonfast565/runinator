"""Typed email package API."""

from typing import Annotated, Any, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class SendResult(TypedDict, total=False):
    sent: bool
    notification_id: str | None
    recipient: str


class NotifyResult(TypedDict, total=False):
    notification_id: str
    title: str


@action(error_handler=errors.translate, metadata=_actions["send"])
def send(
    context: Context,
    *,
    to: str,
    from_: Annotated[str | None, {"name": "from"}] = None,
    subject: str,
    body: str | None = None,
    html_body: str | None = None,
    smtp_host: str | None = None,
    smtp_port: int | None = None,
    smtp_user: str | None = None,
    smtp_password: str | None = None,
) -> SendResult:
    """Send an email via SMTP"""
    return implementation.send(
        context,
        to=to,
        from_=from_,
        subject=subject,
        body=body,
        html_body=html_body,
        smtp_host=smtp_host,
        smtp_port=smtp_port,
        smtp_user=smtp_user,
        smtp_password=smtp_password,
    )


@action(error_handler=errors.translate, metadata=_actions["notify"])
def notify(
    context: Context,
    *,
    title: str,
    body: str | None = None,
    severity: str = "info",
    target: str | None = None,
    metadata: dict[str, Any] | None = None,
) -> NotifyResult:
    """Post an in-app notification visible in Command Center"""
    return implementation.notify(
        context,
        title=title,
        body=body,
        severity=severity,
        target=target,
        metadata=metadata,
    )
