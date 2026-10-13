import base64
import ipaddress
import json
import os
import socket
import time
from urllib.parse import urlsplit

import errors
import httpx

MAX_RESPONSE_BYTES = 16 * 1024 * 1024
ALLOWED_METHODS = {"GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"}


def _validate_target(url):
    parsed = urlsplit(str(url))
    if parsed.scheme not in ("http", "https") or not parsed.hostname:
        raise errors.FORBIDDEN_TARGET.error(
            "only http and https URLs with a host are permitted"
        )
    allowed = {
        name.strip().lower()
        for name in os.environ.get("RUNINATOR_HTTP_ALLOWED_HOSTS", "").split(",")
        if name.strip()
    }
    if parsed.hostname.lower() in allowed:
        return
    addresses = socket.getaddrinfo(
        parsed.hostname,
        parsed.port or (443 if parsed.scheme == "https" else 80),
        type=socket.SOCK_STREAM,
    )
    if not addresses:
        raise errors.FORBIDDEN_TARGET.error("target resolved to no addresses")
    for address in addresses:
        ip = ipaddress.ip_address(address[4][0])
        if (
            ip.is_private
            or ip.is_loopback
            or ip.is_link_local
            or ip.is_unspecified
            or str(ip) == "255.255.255.255"
        ):
            raise errors.FORBIDDEN_TARGET.error(
                "private, loopback, link-local, and metadata targets require an explicit host allowlist"
            )


def _body(body, format):
    if body is None:
        return {}
    if format == "json":
        return {"json": body}
    if format == "form" and isinstance(body, dict):
        return {
            "data": {
                key: value
                if isinstance(value, str)
                else json.dumps(value, separators=(",", ":"))
                for key, value in body.items()
            }
        }
    if format == "text" and isinstance(body, str):
        return {"content": body}
    if format == "bytes" and isinstance(body, str):
        return {"content": base64.b64decode(body, validate=True)}
    raise ValueError(f"invalid body for body_format {format}")


def request(
    context,
    *,
    method,
    url,
    headers=None,
    query=None,
    body=None,
    body_format="json",
    timeout_seconds=None,
    follow_redirects=False,
    expect_status=None,
):
    method = method.upper()
    if method not in ALLOWED_METHODS:
        raise ValueError(f"unsupported method {method}")
    _validate_target(url)
    timeout = max(
        1, min(timeout_seconds or context.deadline_seconds, context.deadline_seconds)
    )
    outgoing_headers = dict(headers or {})
    outgoing_headers.update(
        context.request.get("credential_injections", {}).get("headers", {})
    )
    started = time.monotonic()
    with httpx.Client(
        timeout=timeout,
        headers={"User-Agent": "runinator-http"},
        follow_redirects=False,
    ) as client:
        outbound = client.build_request(
            method,
            url,
            headers=outgoing_headers,
            params=query or {},
            **_body(body, body_format),
        )
        for redirect in range(11):
            response = client.send(outbound, stream=True)
            if follow_redirects and response.next_request is not None:
                if redirect == 10:
                    response.close()
                    raise ValueError("too many redirects")
                try:
                    _validate_target(response.next_request.url)
                except errors.ProviderError:
                    break
                outbound = response.next_request
                response.close()
                continue
            break
        try:
            chunks, count = [], 0
            for chunk in response.iter_bytes():
                count += len(chunk)
                if count > MAX_RESPONSE_BYTES:
                    raise errors.INVALID_RESPONSE.error("response exceeded 16 MiB")
                chunks.append(chunk)
            encoded = b"".join(chunks)
            if "json" in response.headers.get("content-type", "").lower():
                try:
                    content = json.loads(encoded)
                except ValueError as error:
                    raise errors.INVALID_RESPONSE.error(error) from error
            else:
                try:
                    content = encoded.decode("utf-8")
                except UnicodeDecodeError:
                    content = {
                        "base64": base64.b64encode(encoded).decode("ascii"),
                        "encoding": "base64",
                    }
            if (
                expect_status is not None and response.status_code not in expect_status
            ) or (expect_status is None and not 200 <= response.status_code < 300):
                raise errors.UNEXPECTED_STATUS.error(
                    f"received status {response.status_code}"
                )
            context.message(
                f"HTTP request completed with status {response.status_code}"
            )
            return {
                "response": {
                    "status": response.status_code,
                    "headers": dict(response.headers),
                    "body": content,
                    "duration_ms": int((time.monotonic() - started) * 1000),
                }
            }
        finally:
            response.close()
