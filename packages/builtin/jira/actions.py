import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["search"])
def search(context: Context, **parameters):
    return implementation.search(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["fetch"])
def fetch(context: Context, **parameters):
    return implementation.fetch(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["comment"])
def comment(context: Context, **parameters):
    return implementation.comment(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["ensure_comment"])
def ensure_comment(context: Context, **parameters):
    return implementation.ensure_comment(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["comments"])
def comments(context: Context, **parameters):
    return implementation.comments(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["transition"])
def transition(context: Context, **parameters):
    return implementation.transition(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["ensure_transition"])
def ensure_transition(context: Context, **parameters):
    return implementation.ensure_transition(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["poll"])
def poll(context: Context, **parameters):
    return implementation.poll(context, **parameters)
