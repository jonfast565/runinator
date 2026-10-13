"""Typed jira package API."""

from typing import Any, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class IssueStatus(TypedDict):
    __extra_items__ = Any
    name: str


class IssueFields(TypedDict):
    __extra_items__ = Any
    status: IssueStatus
    summary: str


class Issue(TypedDict):
    __extra_items__ = Any
    fields: IssueFields
    key: str


class SearchResult(TypedDict, total=False):
    issues: list[Issue]
    key: str
    fields: IssueFields
    response: Any


class FetchResult(TypedDict, total=False):
    issues: list[Issue]
    key: str
    fields: IssueFields
    response: Any


class CommentResult(TypedDict, total=False):
    issues: list[Issue]
    key: str
    fields: IssueFields
    response: Any


class EnsureCommentResult(TypedDict, total=False):
    created: bool
    operation_key: str
    comment: Any


class Comment(TypedDict):
    __extra_items__ = Any
    author: str
    created: str
    id: str
    text: str


class ImageArtifact(TypedDict):
    __extra_items__ = Any
    filename: str
    mime_type: str
    path: str
    source_url: str


class CommentsResult(TypedDict, total=False):
    key: str
    text: str
    comments: list[Comment]
    images: list[ImageArtifact]
    comment_count: int
    image_count: int


class TransitionResult(TypedDict, total=False):
    issues: list[Issue]
    key: str
    fields: IssueFields
    response: Any


class EnsureTransitionResult(TypedDict, total=False):
    changed: bool
    operation_key: str
    status: Any
    response: Any


class PollResult(TypedDict, total=False):
    issues: list[Issue]
    key: str
    fields: IssueFields
    response: Any


@action(error_handler=errors.translate, metadata=_actions["search"])
def search(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    jql: str,
) -> SearchResult:
    """Search Jira issues using JQL"""
    return implementation.search(
        context,
        base_url=base_url,
        token=token,
        email=email,
        jql=jql,
    )


@action(error_handler=errors.translate, metadata=_actions["fetch"])
def fetch(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
) -> FetchResult:
    """Fetch a single Jira issue by key"""
    return implementation.fetch(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
    )


@action(error_handler=errors.translate, metadata=_actions["comment"])
def comment(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
    body: str,
) -> CommentResult:
    """Add a comment to a Jira issue"""
    return implementation.comment(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
        body=body,
    )


@action(error_handler=errors.translate, metadata=_actions["ensure_comment"])
def ensure_comment(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
    body: str,
    operation_key: str | None = None,
) -> EnsureCommentResult:
    """Ensure a provenance-marked comment exists on a Jira issue"""
    return implementation.ensure_comment(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
        body=body,
        operation_key=operation_key,
    )


@action(error_handler=errors.translate, metadata=_actions["comments"])
def comments(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
    download_dir: str | None = None,
) -> CommentsResult:
    """Fetch and parse Jira issue comments (with images) for AI"""
    return implementation.comments(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
        download_dir=download_dir,
    )


@action(error_handler=errors.translate, metadata=_actions["transition"])
def transition(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
    transition_id: str,
) -> TransitionResult:
    """Transition a Jira issue to a new status"""
    return implementation.transition(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
        transition_id=transition_id,
    )


@action(error_handler=errors.translate, metadata=_actions["ensure_transition"])
def ensure_transition(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
    transition_id: str,
    target_status: str,
    operation_key: str | None = None,
) -> EnsureTransitionResult:
    """Transition a Jira issue only when it has not reached the target status"""
    return implementation.ensure_transition(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
        transition_id=transition_id,
        target_status=target_status,
        operation_key=operation_key,
    )


@action(error_handler=errors.translate, metadata=_actions["poll"])
def poll(
    context: Context,
    *,
    base_url: str,
    token: str,
    email: str | None = None,
    key: str,
) -> PollResult:
    """Poll the status of a Jira issue"""
    return implementation.poll(
        context,
        base_url=base_url,
        token=token,
        email=email,
        key=key,
    )
