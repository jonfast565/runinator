from slack_sdk import WebClient


def _call(context, method, token, **parameters):
    response = getattr(
        WebClient(token=token, timeout=context.deadline_seconds), method
    )(**{key: value for key, value in parameters.items() if value is not None})
    return response.data


def send_message(
    context,
    *,
    token,
    channel,
    text,
    team_id=None,
    attachments=None,
    blocks=None,
    thread_ts=None,
    mrkdwn=None,
    unfurl_links=None,
    unfurl_media=None,
):
    response = _call(
        context,
        "chat_postMessage",
        token,
        channel=channel,
        text=text,
        attachments=attachments,
        blocks=blocks,
        thread_ts=thread_ts,
        mrkdwn=mrkdwn,
        unfurl_links=unfurl_links,
        unfurl_media=unfurl_media,
    )
    if team_id is not None:
        response["interaction_receipt"] = {
            "source": f"slack:{team_id}",
            "scope": response.get("channel"),
            "correlation_key": response.get("ts"),
        }
    return response


def conversations_list(
    context,
    *,
    token,
    types=None,
    exclude_archived=None,
    limit=None,
    cursor=None,
):
    return _call(
        context,
        "conversations_list",
        token,
        types=types,
        exclude_archived=exclude_archived,
        limit=limit,
        cursor=cursor,
    )


def conversations_history(
    context,
    *,
    token,
    channel,
    oldest=None,
    latest=None,
    inclusive=None,
    limit=None,
    cursor=None,
):
    return _call(
        context,
        "conversations_history",
        token,
        channel=channel,
        oldest=oldest,
        latest=latest,
        inclusive=inclusive,
        limit=limit,
        cursor=cursor,
    )


def conversations_replies(
    context,
    *,
    token,
    channel,
    ts,
    oldest=None,
    latest=None,
    inclusive=None,
    limit=None,
    cursor=None,
):
    return _call(
        context,
        "conversations_replies",
        token,
        channel=channel,
        ts=ts,
        oldest=oldest,
        latest=latest,
        inclusive=inclusive,
        limit=limit,
        cursor=cursor,
    )


def conversations_info(
    context,
    *,
    token,
    channel,
    include_num_members=None,
):
    return _call(
        context,
        "conversations_info",
        token,
        channel=channel,
        include_num_members=include_num_members,
    )


def users_info(
    context,
    *,
    token,
    user,
):
    return _call(
        context,
        "users_info",
        token,
        user=user,
    )


def search_messages(
    context,
    *,
    token,
    query,
    count=None,
    page=None,
    sort=None,
    sort_dir=None,
):
    return _call(
        context,
        "search_messages",
        token,
        query=query,
        count=count,
        page=page,
        sort=sort,
        sort_dir=sort_dir,
    )
