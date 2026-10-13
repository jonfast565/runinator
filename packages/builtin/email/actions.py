import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["send"])
def send(context: Context, **parameters):
    return implementation.send(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["notify"])
def notify(context: Context, **parameters):
    return implementation.notify(context, **parameters)
