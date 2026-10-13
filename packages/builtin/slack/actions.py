"""Typed slack package API."""

from typing import Any, NotRequired, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class InteractionReceipt(TypedDict):
    source: str
    scope: Any
    correlation_key: Any


class SendMessageResult(TypedDict, total=False):
    ok: bool
    channel: str
    ts: str
    message: dict[str, Any]
    interaction_receipt: InteractionReceipt


class AttachmentField(TypedDict):
    __extra_items__ = Any
    short: NotRequired[bool]
    title: NotRequired[str]
    value: NotRequired[str]


class Attachment(TypedDict):
    __extra_items__ = Any
    author_icon: NotRequired[str]
    author_link: NotRequired[str]
    author_name: NotRequired[str]
    color: NotRequired[str]
    fallback: NotRequired[str]
    fields: NotRequired[list[AttachmentField]]
    footer: NotRequired[str]
    footer_icon: NotRequired[str]
    image_url: NotRequired[str]
    mrkdwn_in: NotRequired[list[str]]
    pretext: NotRequired[str]
    text: NotRequired[str]
    thumb_url: NotRequired[str]
    title: NotRequired[str]
    title_link: NotRequired[str]
    ts: NotRequired[int]


class ConversationsListResult(TypedDict, total=False):
    ok: bool
    channels: list[dict[str, Any]]
    response_metadata: dict[str, Any]


class ConversationsHistoryResult(TypedDict, total=False):
    ok: bool
    messages: list[dict[str, Any]]
    response_metadata: dict[str, Any]


class ConversationsRepliesResult(TypedDict, total=False):
    ok: bool
    messages: list[dict[str, Any]]
    response_metadata: dict[str, Any]


class ConversationsInfoResult(TypedDict, total=False):
    ok: bool
    channel: dict[str, Any]
    response_metadata: dict[str, Any]


class UsersInfoResult(TypedDict, total=False):
    ok: bool
    user: dict[str, Any]
    response_metadata: dict[str, Any]


class SearchMessagesResult(TypedDict, total=False):
    ok: bool
    messages: dict[str, Any]
    response_metadata: dict[str, Any]


@action(error_handler=errors.translate, metadata=_actions["send_message"])
def send_message(
    context: Context,
    *,
    token: str,
    channel: str,
    text: str,
    team_id: str | None = None,
    attachments: list[Attachment] | None = None,
    blocks: list[dict[str, Any]] | None = None,
    thread_ts: str | None = None,
    mrkdwn: bool | None = None,
    unfurl_links: bool | None = None,
    unfurl_media: bool | None = None,
) -> SendMessageResult:
    """Send a Slack message"""
    return implementation.send_message(
        context,
        token=token,
        channel=channel,
        text=text,
        team_id=team_id,
        attachments=attachments,
        blocks=blocks,
        thread_ts=thread_ts,
        mrkdwn=mrkdwn,
        unfurl_links=unfurl_links,
        unfurl_media=unfurl_media,
    )


@action(error_handler=errors.translate, metadata=_actions["conversations_list"])
def conversations_list(
    context: Context,
    *,
    token: str,
    types: str | None = None,
    exclude_archived: bool | None = None,
    limit: int | None = None,
    cursor: str | None = None,
) -> ConversationsListResult:
    """List channels/conversations the token can see"""
    return implementation.conversations_list(
        context,
        token=token,
        types=types,
        exclude_archived=exclude_archived,
        limit=limit,
        cursor=cursor,
    )


@action(error_handler=errors.translate, metadata=_actions["conversations_history"])
def conversations_history(
    context: Context,
    *,
    token: str,
    channel: str,
    oldest: str | None = None,
    latest: str | None = None,
    inclusive: bool | None = None,
    limit: int | None = None,
    cursor: str | None = None,
) -> ConversationsHistoryResult:
    """Fetch messages in a channel"""
    return implementation.conversations_history(
        context,
        token=token,
        channel=channel,
        oldest=oldest,
        latest=latest,
        inclusive=inclusive,
        limit=limit,
        cursor=cursor,
    )


@action(error_handler=errors.translate, metadata=_actions["conversations_replies"])
def conversations_replies(
    context: Context,
    *,
    token: str,
    channel: str,
    ts: str,
    oldest: str | None = None,
    latest: str | None = None,
    inclusive: bool | None = None,
    limit: int | None = None,
    cursor: str | None = None,
) -> ConversationsRepliesResult:
    """Fetch a thread's replies"""
    return implementation.conversations_replies(
        context,
        token=token,
        channel=channel,
        ts=ts,
        oldest=oldest,
        latest=latest,
        inclusive=inclusive,
        limit=limit,
        cursor=cursor,
    )


@action(error_handler=errors.translate, metadata=_actions["conversations_info"])
def conversations_info(
    context: Context,
    *,
    token: str,
    channel: str,
    include_num_members: bool | None = None,
) -> ConversationsInfoResult:
    """Fetch a single channel's metadata"""
    return implementation.conversations_info(
        context,
        token=token,
        channel=channel,
        include_num_members=include_num_members,
    )


@action(error_handler=errors.translate, metadata=_actions["users_info"])
def users_info(
    context: Context,
    *,
    token: str,
    user: str,
) -> UsersInfoResult:
    """Fetch a single user's profile"""
    return implementation.users_info(
        context,
        token=token,
        user=user,
    )


@action(error_handler=errors.translate, metadata=_actions["search_messages"])
def search_messages(
    context: Context,
    *,
    token: str,
    query: str,
    count: int | None = None,
    page: int | None = None,
    sort: str | None = None,
    sort_dir: str | None = None,
) -> SearchMessagesResult:
    """Search messages (requires a user token with search:read)"""
    return implementation.search_messages(
        context,
        token=token,
        query=query,
        count=count,
        page=page,
        sort=sort,
        sort_dir=sort_dir,
    )
