import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["query"])
def query(context: Context, **parameters):
    return implementation.query(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["execute"])
def execute(context: Context, **parameters):
    return implementation.execute(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["script"])
def script(context: Context, **parameters):
    return implementation.script(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["provision"])
def provision(context: Context, **parameters):
    return implementation.provision(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["inspect"])
def inspect(context: Context, **parameters):
    return implementation.inspect(context, **parameters)
