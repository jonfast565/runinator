import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["api"])
def api(context: Context, **parameters):
    return implementation.api(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["graphql"])
def graphql(context: Context, **parameters):
    return implementation.graphql(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["run"])
def run(context: Context, **parameters):
    return implementation.run(context, **parameters)
