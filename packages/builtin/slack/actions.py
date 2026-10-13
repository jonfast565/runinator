import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["send_message"])
def send_message(context: Context, **parameters):
    return implementation.send_message(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["conversations_list"])
def conversations_list(context: Context, **parameters):
    return implementation.conversations_list(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["conversations_history"])
def conversations_history(context: Context, **parameters):
    return implementation.conversations_history(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["conversations_replies"])
def conversations_replies(context: Context, **parameters):
    return implementation.conversations_replies(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["conversations_info"])
def conversations_info(context: Context, **parameters):
    return implementation.conversations_info(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["users_info"])
def users_info(context: Context, **parameters):
    return implementation.users_info(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["search_messages"])
def search_messages(context: Context, **parameters):
    return implementation.search_messages(context, **parameters)
