import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


@action(error_handler=errors.translate, metadata=_actions["create_pr"])
def create_pr(context: Context, **parameters):
    return implementation.create_pr(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["ensure_pr"])
def ensure_pr(context: Context, **parameters):
    return implementation.ensure_pr(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["reviews"])
def reviews(context: Context, **parameters):
    return implementation.reviews(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["merge_pr"])
def merge_pr(context: Context, **parameters):
    return implementation.merge_pr(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["comments"])
def comments(context: Context, **parameters):
    return implementation.comments(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["add_comment"])
def add_comment(context: Context, **parameters):
    return implementation.add_comment(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["ensure_comment"])
def ensure_comment(context: Context, **parameters):
    return implementation.ensure_comment(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["request_reviewers"])
def request_reviewers(context: Context, **parameters):
    return implementation.request_reviewers(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["add_assignees"])
def add_assignees(context: Context, **parameters):
    return implementation.add_assignees(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["checks"])
def checks(context: Context, **parameters):
    return implementation.checks(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["checks_summary"])
def checks_summary(context: Context, **parameters):
    return implementation.checks_summary(context, **parameters)


@action(
    error_handler=errors.translate, metadata=_actions["exact_revision_check_summary"]
)
def exact_revision_check_summary(context: Context, **parameters):
    return implementation.exact_revision_check_summary(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["dispatch"])
def dispatch(context: Context, **parameters):
    return implementation.dispatch(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["workflow_runs"])
def workflow_runs(context: Context, **parameters):
    return implementation.workflow_runs(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["rerun_workflow"])
def rerun_workflow(context: Context, **parameters):
    return implementation.rerun_workflow(context, **parameters)


@action(error_handler=errors.translate, metadata=_actions["rerequest_check"])
def rerequest_check(context: Context, **parameters):
    return implementation.rerequest_check(context, **parameters)
