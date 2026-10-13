import re
from pathlib import Path

import errors
from jira import JIRA


def _client(context, base_url, token, email=None):
    auth = {"basic_auth": (email, token)} if email else {"token_auth": token}
    return JIRA(
        server=base_url,
        options={"rest_api_version": "3"},
        timeout=context.deadline_seconds,
        **auth,
    )


def _issue_response(issue):
    return issue.raw


def _document(text):
    return {
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}],
    }


def render_comment_body(body):
    if not isinstance(body, dict):
        return ""

    def walk(node):
        kind = node.get("type")
        if kind == "text":
            return node.get("text", "")
        if kind == "hardBreak":
            return "\n"
        if kind in ("media", "mediaInline"):
            attributes = node.get("attrs", {})
            return f"[image: {attributes.get('alt', attributes.get('__fileName', 'image'))}]"
        if kind == "mention":
            return node.get("attrs", {}).get("text", "")
        text = "- " if kind == "listItem" else ""
        text += "".join(walk(child) for child in node.get("content", []))
        if kind in (
            "paragraph",
            "heading",
            "blockquote",
            "listItem",
            "mediaSingle",
            "codeBlock",
            "rule",
        ):
            text += "\n"
        return text

    return re.sub(r"\n{3,}", "\n\n", walk(body)).strip()


def _comments(client, key):
    rows, start = [], 0
    for _ in range(100):
        page = client.comments(key, start_at=start, max_results=100)
        if not page:
            return rows
        rows.extend(comment.raw for comment in page)
        start += len(page)
        if len(page) < 100:
            return rows
    raise errors.POLL_INCOMPLETE.error(
        "comments exceeded the 100-page pagination budget"
    )


def search(context, *, base_url, token, jql, email=None):
    client = _client(context, base_url, token, email)
    issues, token, seen = [], None, set()
    for _ in range(100):
        page = client.enhanced_search_issues(
            jql, fields="*all", maxResults=100, nextPageToken=token, json_result=True
        )
        issues.extend(page.get("issues", []))
        token = None if page.get("isLast") else page.get("nextPageToken")
        if token is None:
            return {"issues": issues, "total": len(issues)}
        if token in seen:
            raise errors.POLL_INCOMPLETE.error("search repeated a pagination cursor")
        seen.add(token)
    raise errors.POLL_INCOMPLETE.error("search exceeded the 100-page pagination budget")


def fetch(context, *, base_url, token, key, email=None):
    return _issue_response(_client(context, base_url, token, email).issue(key))


def poll(context, *, base_url, token, email=None, key):
    return fetch(context, base_url=base_url, token=token, email=email, key=key)


def comment(context, *, base_url, token, key, body, email=None):
    client = _client(context, base_url, token, email)
    return client.add_comment(key, _document(body)).raw


def ensure_comment(
    context, *, base_url, token, key, body, operation_key=None, email=None
):
    client = _client(context, base_url, token, email)
    operation_key = _operation_key(context, operation_key)
    marker = f"[runinator-operation:{operation_key}]"
    previous = next(
        (
            comment
            for comment in _comments(client, key)
            if marker in render_comment_body(comment.get("body"))
        ),
        None,
    )
    result = (
        previous
        if previous is not None
        else client.add_comment(key, _document(body + "\n\n" + marker)).raw
    )
    return {
        "created": previous is None,
        "operation_key": operation_key,
        "comment": result,
    }


def comments(context, *, base_url, token, key, email=None, download_dir=None):
    client = _client(context, base_url, token, email)
    rendered, text, images = [], [], []
    for row in _comments(client, key):
        author = row.get("author", {}).get("displayName", "unknown")
        created = row.get("created", "")
        body = render_comment_body(row.get("body"))
        rendered.append(
            {
                "id": row.get("id", ""),
                "author": author,
                "created": created,
                "text": body,
            }
        )
        text.append(f"[{author} — {created}]\n{body}")
    attachments = (
        client.issue(key, fields="attachment")
        .raw.get("fields", {})
        .get("attachment", [])
    )
    target = (
        download_dir if download_dir is not None else context.request["artifact_dir"]
    )
    if target:
        Path(target).mkdir(parents=True, exist_ok=True)
    for attachment in attachments:
        mime, url = attachment.get("mimeType", ""), attachment.get("content", "")
        if not mime.startswith("image/") or not url:
            continue
        content = client.attachment(attachment["id"]).get()
        filename = attachment.get("filename", "image")
        cleaned = (
            "".join(
                character if character.isalnum() or character in ".-_" else "_"
                for character in filename
            ).strip("_")
            or "image"
        )
        identifier = attachment.get("id")
        stem = f"{identifier}-{cleaned}" if identifier else cleaned
        path = ""
        if target:
            destination = Path(target) / stem
            destination.write_bytes(content)
            path = str(destination)
            context.emit(
                {
                    "type": "artifact",
                    "name": stem,
                    "mime_type": mime,
                    "size_bytes": len(content),
                    "uri": path,
                    "metadata": {
                        "provider": "JIRA",
                        "issue": key,
                        "filename": filename,
                    },
                }
            )
        images.append(
            {
                "attachment_id": identifier,
                "filename": filename,
                "mime_type": mime,
                "source_url": url,
                "path": path,
                "size_bytes": len(content),
            }
        )
    return {
        "key": key,
        "text": "\n\n---\n\n".join(text),
        "comments": rendered,
        "images": images,
        "comment_count": len(rendered),
        "image_count": len(images),
    }


def transition(context, *, base_url, token, key, transition_id, email=None):
    client = _client(context, base_url, token, email)
    return client.transition_issue(key, transition_id)


def ensure_transition(
    context,
    *,
    base_url,
    token,
    key,
    transition_id,
    target_status,
    operation_key=None,
    email=None,
):
    client = _client(context, base_url, token, email)
    operation_key = _operation_key(context, operation_key)
    issue = client.issue(key, fields="status")
    status = issue.raw.get("fields", {}).get("status", {})
    changed = target_status not in (status.get("id"), status.get("name"))
    response = (
        client.transition_issue(
            key,
            transition_id,
            comment=_document(f"[runinator-operation:{operation_key}]"),
        )
        if changed
        else issue.raw
    )
    return {
        "changed": changed,
        "operation_key": operation_key,
        "status": status,
        "response": response,
    }


def _operation_key(context, value):
    try:
        return context.operation_key(value)
    except ValueError as error:
        raise errors.MISSING_OPERATION_KEY.error() from error
