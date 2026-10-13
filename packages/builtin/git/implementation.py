from pathlib import Path

import errors


def _git(context, *arguments, cwd=None):
    return context.exec(["git", *map(str, arguments)], cwd=cwd)


def _result(context, action, stdout, workspace=None):
    context.message(f"Git action {action} completed")
    result = {"stdout": stdout, "action": action}
    if workspace is not None:
        result["workspace"] = workspace
    return result


def _workspace(context, configured=None):
    return context.workspace or configured or "."


def worktree(context, *, branch, path, repo=None):
    output = _git(context, "worktree", "add", "-B", branch, path, cwd=repo or ".")
    return _result(context, "worktree", output["stdout"], path)


def attempt_worktree(context, *, branch, path=None, repo=None, base_ref=None):
    path = context.workspace or path
    if not path:
        raise errors.WORKSPACE_SAFETY.error(
            "attempt_worktree requires a current workspace affinity or path"
        )
    workspace = Path(path)
    if workspace.exists():
        if any(workspace.iterdir()):
            current = _git(context, "branch", "--show-current", cwd=path)[
                "stdout"
            ].strip()
            if current != branch:
                raise errors.WORKSPACE_SAFETY.error(
                    f"existing workspace {path} is not branch {branch}"
                )
            return _result(
                context,
                "attempt_worktree",
                "worktree already matched the requested branch",
                path,
            )
        workspace.rmdir()
    arguments = ["worktree", "add", "-B", branch, path]
    if base_ref is not None:
        arguments.append(base_ref)
    output = _git(context, *arguments, cwd=repo or ".")
    return _result(context, "attempt_worktree", output["stdout"], path)


def prepare_checkout(context, *, repository, revision):
    directory = context.workspace
    if not directory:
        raise errors.WORKSPACE_SAFETY.error(
            "prepare_checkout requires a current orchestration workspace affinity"
        )
    repository, revision = repository.strip(), revision.strip()
    if not repository or not revision:
        raise ValueError("repository and revision must not be empty")
    workspace = Path(directory)
    if workspace.joinpath(".git").exists():
        origin = _git(context, "remote", "get-url", "origin", cwd=directory)[
            "stdout"
        ].strip()
        if origin != repository:
            raise errors.WORKSPACE_SAFETY.error(
                f"workspace origin {origin} does not match requested repository {repository}"
            )
    else:
        if any(workspace.iterdir()):
            raise errors.WORKSPACE_SAFETY.error(
                f"workspace {directory} is not empty and is not a git checkout"
            )
        _git(context, "clone", "--", repository, directory)
    sha = _git(context, "rev-parse", f"{revision}^{{commit}}", cwd=directory)[
        "stdout"
    ].strip()
    # Always safe to repeat an exact detached checkout; this also handles an unborn HEAD.
    _git(context, "checkout", "--detach", sha, cwd=directory)
    context.message("Git checkout is ready")
    return {
        "repository": repository,
        "revision": revision,
        "sha": sha,
        "workspace": directory,
    }


def branch(context, *, workspace=None):
    return _result(
        context,
        "branch",
        _git(context, "branch", "--show-current", cwd=workspace or ".")["stdout"],
    )


def commit(context, *, message, workspace=None):
    _git(context, "add", ".", cwd=workspace or ".")
    return _result(
        context,
        "commit",
        _git(context, "commit", "-m", message, cwd=workspace or ".")["stdout"],
    )


def push(context, *, branch, workspace=None, remote=None, set_upstream=None):
    arguments = (
        ["push"]
        + (["-u"] if set_upstream is not False else [])
        + [remote or "origin", branch]
    )
    return _result(
        context, "push", _git(context, *arguments, cwd=workspace or ".")["stdout"]
    )


def diff(context, *, workspace=None):
    return _result(
        context, "diff", _git(context, "diff", "--stat", cwd=workspace or ".")["stdout"]
    )


def capture_revision(context, *, workspace=None):
    directory = _workspace(context, workspace)
    sha = _git(context, "rev-parse", "HEAD", cwd=directory)["stdout"].strip()
    name = _git(context, "branch", "--show-current", cwd=directory)["stdout"].strip()
    dirty = bool(
        _git(context, "status", "--porcelain", cwd=directory)["stdout"].strip()
    )
    context.message("git revision captured")
    return {"sha": sha, "branch": name, "dirty": dirty, "action": "capture_revision"}


def archive_patch(context, *, workspace=None, name=None):
    directory = _workspace(context, workspace)
    revision = capture_revision(context, workspace=directory)
    patch = _git(context, "diff", "--binary", "HEAD", cwd=directory)["stdout"]
    name = "".join(
        character
        if character.isascii() and (character.isalnum() or character in ".-_")
        else "_"
        for character in (name or "candidate.patch")
    )
    if not name.strip("._"):
        name = "candidate.patch"
    path = context.artifact(
        name, patch, "text/x-diff", {"provider": "git", "sha": revision["sha"]}
    )
    context.message("git patch archived")
    return {
        "sha": revision["sha"],
        "dirty": revision["dirty"],
        "patch_path": path,
        "size_bytes": len(patch.encode()),
    }


def promote_revision(
    context,
    *,
    candidate_sha,
    target_ref,
    workspace=None,
    repo=None,
    expected_target_sha=None,
    remote=None,
    push=False,
):
    if not target_ref.startswith("refs/heads/"):
        raise errors.WORKSPACE_SAFETY.error("target_ref must be beneath refs/heads/")
    workspace = _workspace(context, workspace)
    repo = repo or workspace
    candidate = _git(
        context, "rev-parse", "--verify", f"{candidate_sha}^{{commit}}", cwd=repo
    )["stdout"].strip()
    head = _git(context, "rev-parse", "HEAD", cwd=workspace)["stdout"].strip()
    if head != candidate:
        raise errors.REVISION_MISMATCH.error(
            f"workspace HEAD {head} does not match candidate {candidate}"
        )
    refs = _git(
        context,
        "for-each-ref",
        "--format=%(refname) %(objectname)",
        target_ref,
        cwd=repo,
    )["stdout"]
    previous = next(
        (
            line.split()[1]
            for line in refs.splitlines()
            if line.split()[0] == target_ref
        ),
        None,
    )
    if previous != candidate:
        if expected_target_sha is not None and previous != expected_target_sha:
            raise errors.REVISION_MISMATCH.error(
                f"target {target_ref} is {previous or 'absent'}, expected {expected_target_sha}"
            )
        arguments = ["update-ref", target_ref, candidate]
        if expected_target_sha is not None:
            arguments.append(expected_target_sha)
        _git(context, *arguments, cwd=repo)
    pushed = False
    if push:
        remote = remote or "origin"
        refs = _git(context, "ls-remote", remote, target_ref, cwd=repo)[
            "stdout"
        ].split()
        remote_sha = refs[0] if refs else None
        if remote_sha != candidate:
            if expected_target_sha is not None and remote_sha != expected_target_sha:
                raise errors.REVISION_MISMATCH.error(
                    f"remote target {target_ref} is {remote_sha or 'absent'}, expected {expected_target_sha}"
                )
            arguments = ["push"]
            if expected_target_sha is not None:
                arguments.append(
                    f"--force-with-lease={target_ref}:{expected_target_sha}"
                )
            _git(context, *arguments, remote, f"{candidate}:{target_ref}", cwd=repo)
            pushed = True
    context.message("git revision promoted")
    return {
        "candidate_sha": candidate,
        "target_ref": target_ref,
        "previous_target_sha": previous,
        "pushed": pushed,
    }


def cleanup(context, *, path, repo=None):
    if not Path(path).exists():
        return _result(context, "cleanup", "worktree already absent", path)
    return _result(
        context,
        "cleanup",
        _git(context, "worktree", "remove", path, cwd=repo or ".")["stdout"],
    )
