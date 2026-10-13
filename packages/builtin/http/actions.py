import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["request"])
def request(context: Context, **parameters):
    return implementation.request(context, **parameters)
