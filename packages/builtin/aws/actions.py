import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["dynamo_dump"])
def dynamo_dump(context: Context, **parameters):
    return implementation.dynamo_dump(context, **parameters)
