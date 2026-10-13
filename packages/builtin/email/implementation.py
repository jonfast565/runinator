import os
import smtplib
from email.message import EmailMessage
from email.utils import parseaddr

import errors
import httpx


def _notification(
    context, *, channel, title, body=None, severity="info", target=None, metadata=None
):
    service = os.environ.get("RUNINATOR_SERVICE_URL", "").rstrip("/")
    if not service:
        raise errors.NOTIFICATION_SERVICE_URL.error()
    payload = {
        "workflow_run_id": context.request["run_id"],
        "channel": channel,
        "severity": severity,
        "title": title,
        "body": body,
        "target": target,
        "metadata": metadata,
    }
    with httpx.Client(timeout=min(30, context.deadline_seconds)) as client:
        response = client.post(f"{service}/notifications", json=payload)
        response.raise_for_status()
        identifier = response.json().get("id")
    if not isinstance(identifier, str):
        raise errors.NOTIFICATION_RESPONSE.error("missing notification id")
    return identifier


def send(context, **parameters):
    recipient, subject = parameters["to"], parameters["subject"]
    if not recipient.strip() or not subject.strip():
        raise errors.INVALID.error("recipient and subject must not be empty")
    host = parameters.get("smtp_host") or os.environ.get("SMTP_HOST")
    if not host:
        raise errors.SMTP_CONFIG.error("smtp_host or SMTP_HOST is required")
    port = parameters.get("smtp_port") or int(os.environ.get("SMTP_PORT", "587"))
    user = parameters.get("smtp_user") or os.environ.get("SMTP_USER", "")
    password = parameters.get("smtp_password") or os.environ.get("SMTP_PASSWORD", "")
    sender = parameters.get("from") or os.environ.get("SMTP_FROM", user)
    if not sender.strip() or not parseaddr(sender)[1] or not parseaddr(recipient)[1]:
        raise errors.INVALID.error("valid sender and recipient mailboxes are required")
    body = parameters.get("body") or ""
    message = EmailMessage()
    message["To"], message["From"], message["Subject"] = recipient, sender, subject
    if parameters.get("html_body") is not None:
        message.set_content(parameters["html_body"], subtype="html")
    else:
        message.set_content(body)
    factory = smtplib.SMTP_SSL if port == 465 else smtplib.SMTP
    with factory(host, port, timeout=context.deadline_seconds) as connection:
        if port != 465:
            connection.starttls()
        if user:
            connection.login(user, password)
        connection.send_message(message)
    try:
        identifier = _notification(
            context,
            channel="email",
            title=f"Email: {subject}",
            body=body,
            target=recipient,
            metadata={"subject": subject, "from": sender},
        )
    except (httpx.HTTPError, ValueError, errors.ProviderError):
        identifier = None
    context.message(f"Email sent to {recipient}")
    return {"sent": True, "notification_id": identifier, "recipient": recipient}


def notify(context, *, title, body=None, severity="info", target=None, metadata=None):
    if not title.strip():
        raise errors.NOTIFICATION_INVALID_PARAMS.error("title must not be empty")
    identifier = _notification(
        context,
        channel="in_app",
        title=title,
        body=body,
        severity=severity,
        target=target,
        metadata=metadata,
    )
    context.message(f"Notification posted: {title}")
    return {"notification_id": identifier, "title": title}
