import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["worktree"])
def worktree(context: Context, **parameters):
    return implementation.worktree(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["attempt_worktree"])
def attempt_worktree(context: Context, **parameters):
    return implementation.attempt_worktree(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["prepare_checkout"])
def prepare_checkout(context: Context, **parameters):
    return implementation.prepare_checkout(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["branch"])
def branch(context: Context, **parameters):
    return implementation.branch(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["commit"])
def commit(context: Context, **parameters):
    return implementation.commit(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["push"])
def push(context: Context, **parameters):
    return implementation.push(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["diff"])
def diff(context: Context, **parameters):
    return implementation.diff(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["capture_revision"])
def capture_revision(context: Context, **parameters):
    return implementation.capture_revision(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["archive_patch"])
def archive_patch(context: Context, **parameters):
    return implementation.archive_patch(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["promote_revision"])
def promote_revision(context: Context, **parameters):
    return implementation.promote_revision(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["cleanup"])
def cleanup(context: Context, **parameters):
    return implementation.cleanup(context, **parameters)
