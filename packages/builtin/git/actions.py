"""Typed git package API."""

from typing import TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class WorktreeResult(TypedDict, total=False):
    stdout: str
    action: str
    workspace: str


class AttemptWorktreeResult(TypedDict, total=False):
    stdout: str
    action: str
    workspace: str


class PrepareCheckoutResult(TypedDict, total=False):
    repository: str
    revision: str
    sha: str
    workspace: str


class BranchResult(TypedDict, total=False):
    stdout: str
    action: str


class CommitResult(TypedDict, total=False):
    stdout: str
    action: str


class PushResult(TypedDict, total=False):
    stdout: str
    action: str


class DiffResult(TypedDict, total=False):
    stdout: str
    action: str


class CaptureRevisionResult(TypedDict, total=False):
    sha: str
    branch: str
    dirty: bool
    action: str


class ArchivePatchResult(TypedDict, total=False):
    sha: str
    dirty: bool
    patch_path: str
    size_bytes: int


class PromoteRevisionResult(TypedDict, total=False):
    candidate_sha: str
    target_ref: str
    previous_target_sha: str
    pushed: bool


class CleanupResult(TypedDict, total=False):
    stdout: str
    action: str


@action(error_handler=errors.translate, metadata=_actions["worktree"])
def worktree(
    context: Context,
    *,
    repo: str = ".",
    branch: str,
    path: str,
) -> WorktreeResult:
    """Manage git worktrees"""
    return implementation.worktree(
        context,
        repo=repo,
        branch=branch,
        path=path,
    )


@action(error_handler=errors.translate, metadata=_actions["attempt_worktree"])
def attempt_worktree(
    context: Context,
    *,
    repo: str = ".",
    branch: str,
    path: str | None = None,
    base_ref: str | None = None,
) -> AttemptWorktreeResult:
    """Create or reconcile the current attempt's fenced worktree"""
    return implementation.attempt_worktree(
        context,
        repo=repo,
        branch=branch,
        path=path,
        base_ref=base_ref,
    )


@action(error_handler=errors.translate, metadata=_actions["prepare_checkout"])
def prepare_checkout(
    context: Context,
    *,
    repository: str,
    revision: str,
) -> PrepareCheckoutResult:
    """Clone and pin a repository inside the assigned orchestration workspace"""
    return implementation.prepare_checkout(
        context,
        repository=repository,
        revision=revision,
    )


@action(error_handler=errors.translate, metadata=_actions["branch"])
def branch(
    context: Context,
    *,
    workspace: str = ".",
) -> BranchResult:
    """Get current branch name"""
    return implementation.branch(
        context,
        workspace=workspace,
    )


@action(error_handler=errors.translate, metadata=_actions["commit"])
def commit(
    context: Context,
    *,
    workspace: str = ".",
    message: str,
) -> CommitResult:
    """Add and commit all changes"""
    return implementation.commit(
        context,
        workspace=workspace,
        message=message,
    )


@action(error_handler=errors.translate, metadata=_actions["push"])
def push(
    context: Context,
    *,
    workspace: str = ".",
    remote: str = "origin",
    branch: str,
    set_upstream: bool = True,
) -> PushResult:
    """Push a branch to a remote"""
    return implementation.push(
        context,
        workspace=workspace,
        remote=remote,
        branch=branch,
        set_upstream=set_upstream,
    )


@action(error_handler=errors.translate, metadata=_actions["diff"])
def diff(
    context: Context,
    *,
    workspace: str = ".",
) -> DiffResult:
    """Get git diff summary"""
    return implementation.diff(
        context,
        workspace=workspace,
    )


@action(error_handler=errors.translate, metadata=_actions["capture_revision"])
def capture_revision(
    context: Context,
    *,
    workspace: str = ".",
) -> CaptureRevisionResult:
    """Capture the exact revision and dirty state of the fenced workspace"""
    return implementation.capture_revision(
        context,
        workspace=workspace,
    )


@action(error_handler=errors.translate, metadata=_actions["archive_patch"])
def archive_patch(
    context: Context,
    *,
    workspace: str = ".",
    name: str | None = None,
) -> ArchivePatchResult:
    """Capture the workspace patch and current revision as evidence"""
    return implementation.archive_patch(
        context,
        workspace=workspace,
        name=name,
    )


@action(error_handler=errors.translate, metadata=_actions["promote_revision"])
def promote_revision(
    context: Context,
    *,
    workspace: str | None = None,
    repo: str | None = None,
    candidate_sha: str,
    target_ref: str,
    expected_target_sha: str | None = None,
    remote: str = "origin",
    push: bool = False,
) -> PromoteRevisionResult:
    """Guard and promote the fenced workspace revision to a branch ref"""
    return implementation.promote_revision(
        context,
        workspace=workspace,
        repo=repo,
        candidate_sha=candidate_sha,
        target_ref=target_ref,
        expected_target_sha=expected_target_sha,
        remote=remote,
        push=push,
    )


@action(error_handler=errors.translate, metadata=_actions["cleanup"])
def cleanup(
    context: Context,
    *,
    repo: str = ".",
    path: str,
) -> CleanupResult:
    """Remove git worktree"""
    return implementation.cleanup(
        context,
        repo=repo,
        path=path,
    )
