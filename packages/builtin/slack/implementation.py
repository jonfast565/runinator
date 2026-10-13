from slack_sdk import WebClient


def _call(context, method, token, **parameters):
    response = getattr(
        WebClient(token=token, timeout=context.deadline_seconds), method
    )(**{key: value for key, value in parameters.items() if value is not None})
    return response.data


def send_message(context, *, token, **parameters):
    team_id = parameters.pop("team_id", None)
    response = _call(context, "chat_postMessage", token, **parameters)
    if team_id is not None:
        response["interaction_receipt"] = {
            "source": f"slack:{team_id}",
            "scope": response.get("channel"),
            "correlation_key": response.get("ts"),
        }
    return response


def conversations_list(context, *, token, **parameters):
    return _call(context, "conversations_list", token, **parameters)


def conversations_history(context, *, token, **parameters):
    return _call(context, "conversations_history", token, **parameters)


def conversations_replies(context, *, token, **parameters):
    return _call(context, "conversations_replies", token, **parameters)


def conversations_info(context, *, token, **parameters):
    return _call(context, "conversations_info", token, **parameters)


def users_info(context, *, token, **parameters):
    return _call(context, "users_info", token, **parameters)


def search_messages(context, *, token, **parameters):
    return _call(context, "search_messages", token, **parameters)
