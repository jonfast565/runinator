"""Typed github package API."""

from typing import Any, Literal, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class PullHead(TypedDict):
    __extra_items__ = Any
    ref: str
    sha: str


class CreatePrResult(TypedDict, total=False):
    number: int
    html_url: str
    head: PullHead
    response: Any


class EnsurePrResult(TypedDict, total=False):
    number: int
    html_url: str
    head: PullHead
    response: Any


class ReviewsResult(TypedDict, total=False):
    response: Any


class MergePrResult(TypedDict, total=False):
    response: Any


class CommentsResult(TypedDict, total=False):
    response: Any


class AddCommentResult(TypedDict, total=False):
    response: Any


class EnsureCommentResult(TypedDict, total=False):
    created: bool
    operation_key: str
    comment: Any


class RequestReviewersResult(TypedDict, total=False):
    response: Any


class AddAssigneesResult(TypedDict, total=False):
    response: Any


class ChecksResult(TypedDict, total=False):
    response: Any


class ChecksSummaryResult(TypedDict, total=False):
    status: str
    passed: int
    pending: int
    failed: int
    total: int
    raw: Any


class ExactRevisionCheckSummaryResult(TypedDict, total=False):
    revision: str
    status: str
    passed: int
    pending: int
    failed: int
    total: int
    raw: Any


class DispatchResult(TypedDict, total=False):
    response: Any


class WorkflowRunsResult(TypedDict, total=False):
    response: Any


class RerunWorkflowResult(TypedDict, total=False):
    response: Any


class RerequestCheckResult(TypedDict, total=False):
    response: Any


@action(error_handler=errors.translate, metadata=_actions["create_pr"])
def create_pr(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    title: str,
    head: str,
    base_branch: str = "main",
    body: str = "",
    operation_key: str | None = None,
) -> CreatePrResult:
    """Create or update a pull request by head"""
    return implementation.create_pr(
        context,
        token=token,
        owner=owner,
        repo=repo,
        title=title,
        head=head,
        base_branch=base_branch,
        body=body,
        operation_key=operation_key,
    )


@action(error_handler=errors.translate, metadata=_actions["ensure_pr"])
def ensure_pr(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    title: str,
    head: str,
    base_branch: str = "main",
    body: str | None = None,
) -> EnsurePrResult:
    """Ensure one open pull request exists for a head"""
    return implementation.ensure_pr(
        context,
        token=token,
        owner=owner,
        repo=repo,
        title=title,
        head=head,
        base_branch=base_branch,
        body=body,
    )


@action(error_handler=errors.translate, metadata=_actions["reviews"])
def reviews(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    pull_number: str,
) -> ReviewsResult:
    """Read pull request reviews"""
    return implementation.reviews(
        context,
        token=token,
        owner=owner,
        repo=repo,
        pull_number=pull_number,
    )


@action(error_handler=errors.translate, metadata=_actions["merge_pr"])
def merge_pr(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    pull_number: str,
    merge_method: Literal["merge", "squash", "rebase"] = "squash",
    commit_title: str | None = None,
    commit_message: str | None = None,
    sha: str | None = None,
) -> MergePrResult:
    """Merge a pull request"""
    return implementation.merge_pr(
        context,
        token=token,
        owner=owner,
        repo=repo,
        pull_number=pull_number,
        merge_method=merge_method,
        commit_title=commit_title,
        commit_message=commit_message,
        sha=sha,
    )


@action(error_handler=errors.translate, metadata=_actions["comments"])
def comments(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    issue_number: str,
) -> CommentsResult:
    """Read issue or PR comments"""
    return implementation.comments(
        context,
        token=token,
        owner=owner,
        repo=repo,
        issue_number=issue_number,
    )


@action(error_handler=errors.translate, metadata=_actions["add_comment"])
def add_comment(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    issue_number: str,
    body: str,
) -> AddCommentResult:
    """Add a comment to an issue or pull request"""
    return implementation.add_comment(
        context,
        token=token,
        owner=owner,
        repo=repo,
        issue_number=issue_number,
        body=body,
    )


@action(error_handler=errors.translate, metadata=_actions["ensure_comment"])
def ensure_comment(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    issue_number: str,
    body: str,
    operation_key: str | None = None,
) -> EnsureCommentResult:
    """Ensure a provenance-marked comment exists on an issue or pull request"""
    return implementation.ensure_comment(
        context,
        token=token,
        owner=owner,
        repo=repo,
        issue_number=issue_number,
        body=body,
        operation_key=operation_key,
    )


@action(error_handler=errors.translate, metadata=_actions["request_reviewers"])
def request_reviewers(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    pull_number: str,
    reviewers: list[str] | None = None,
    team_reviewers: list[str] | None = None,
) -> RequestReviewersResult:
    """Request reviewers on a pull request"""
    return implementation.request_reviewers(
        context,
        token=token,
        owner=owner,
        repo=repo,
        pull_number=pull_number,
        reviewers=reviewers,
        team_reviewers=team_reviewers,
    )


@action(error_handler=errors.translate, metadata=_actions["add_assignees"])
def add_assignees(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    issue_number: str,
    assignees: list[str],
) -> AddAssigneesResult:
    """Add assignees to an issue or pull request"""
    return implementation.add_assignees(
        context,
        token=token,
        owner=owner,
        repo=repo,
        issue_number=issue_number,
        assignees=assignees,
    )


@action(error_handler=errors.translate, metadata=_actions["checks"])
def checks(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    ref: str,
) -> ChecksResult:
    """Read check runs for a reference"""
    return implementation.checks(
        context,
        token=token,
        owner=owner,
        repo=repo,
        ref=ref,
    )


@action(error_handler=errors.translate, metadata=_actions["checks_summary"])
def checks_summary(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    ref: str,
) -> ChecksSummaryResult:
    """Summarize check runs for a reference"""
    return implementation.checks_summary(
        context,
        token=token,
        owner=owner,
        repo=repo,
        ref=ref,
    )


@action(
    error_handler=errors.translate, metadata=_actions["exact_revision_check_summary"]
)
def exact_revision_check_summary(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    revision: str,
) -> ExactRevisionCheckSummaryResult:
    """Summarize check runs and reject results for any other revision"""
    return implementation.exact_revision_check_summary(
        context,
        token=token,
        owner=owner,
        repo=repo,
        revision=revision,
    )


@action(error_handler=errors.translate, metadata=_actions["dispatch"])
def dispatch(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    workflow_id: str,
    ref: str,
    inputs: dict[str, str] | None = None,
) -> DispatchResult:
    """Dispatch a workflow run"""
    return implementation.dispatch(
        context,
        token=token,
        owner=owner,
        repo=repo,
        workflow_id=workflow_id,
        ref=ref,
        inputs=inputs,
    )


@action(error_handler=errors.translate, metadata=_actions["workflow_runs"])
def workflow_runs(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    branch: str | None = None,
    event: str | None = None,
    status: str | None = None,
    workflow_id: str | None = None,
) -> WorkflowRunsResult:
    """List actions workflow runs"""
    return implementation.workflow_runs(
        context,
        token=token,
        owner=owner,
        repo=repo,
        branch=branch,
        event=event,
        status=status,
        workflow_id=workflow_id,
    )


@action(error_handler=errors.translate, metadata=_actions["rerun_workflow"])
def rerun_workflow(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    run_id: str,
) -> RerunWorkflowResult:
    """Rerun a GitHub Actions workflow run"""
    return implementation.rerun_workflow(
        context,
        token=token,
        owner=owner,
        repo=repo,
        run_id=run_id,
    )


@action(error_handler=errors.translate, metadata=_actions["rerequest_check"])
def rerequest_check(
    context: Context,
    *,
    token: str | None = None,
    owner: str,
    repo: str,
    check_run_id: str,
) -> RerequestCheckResult:
    """Request that a GitHub check run execute again"""
    return implementation.rerequest_check(
        context,
        token=token,
        owner=owner,
        repo=repo,
        check_run_id=check_run_id,
    )
