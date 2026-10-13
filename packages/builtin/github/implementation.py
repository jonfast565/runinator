import os

import errors
from github import Auth, Github


def _repository(context, token, owner, repo):
    token = token or os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        token = context.exec(["gh", "auth", "token"])["stdout"].strip()
    return Github(auth=Auth.Token(token), timeout=context.deadline_seconds).get_repo(
        f"{owner}/{repo}"
    )


def _raw(value):
    return value.raw_data if hasattr(value, "raw_data") else value


def _list(values):
    return [_raw(value) for value in values]


def create_pr(
    context,
    *,
    token=None,
    owner,
    repo,
    title,
    head,
    base_branch="main",
    body="",
    operation_key=None,
):
    repository = _repository(context, token, owner, repo)
    qualified_head = head if ":" in head else f"{owner}:{head}"
    pulls = list(repository.get_pulls(state="open", head=qualified_head))
    if pulls:
        pull = pulls[0]
        pull.edit(title=title, body=body, base=base_branch)
    else:
        pull = repository.create_pull(
            title=title, head=head, base=base_branch, body=body
        )
    return {
        "number": pull.number,
        "html_url": pull.html_url,
        "head": {"ref": pull.head.ref, "sha": pull.head.sha},
        "response": pull.raw_data,
    }


def ensure_pr(
    context, *, token=None, owner, repo, title, head, base_branch="main", body=None
):
    operation_key = _operation_key(context, None)
    marker = f"<!-- runinator-operation:{operation_key} -->"
    body = body or ""
    if marker not in body:
        body = f"{body}\n\n{marker}" if body else marker
    return create_pr(
        context,
        token=token,
        owner=owner,
        repo=repo,
        title=title,
        head=head,
        base_branch=base_branch,
        body=body,
    )


def reviews(context, *, token=None, owner, repo, pull_number):
    return {
        "response": _list(
            _repository(context, token, owner, repo).get_pull(pull_number).get_reviews()
        )
    }


def merge_pr(
    context,
    *,
    token=None,
    owner,
    repo,
    pull_number,
    merge_method="squash",
    commit_title=None,
    commit_message=None,
    sha=None,
):
    options = {
        k: v
        for k, v in {
            "merge_method": merge_method,
            "commit_title": commit_title,
            "commit_message": commit_message,
            "sha": sha,
        }.items()
        if v is not None
    }
    return {
        "response": _raw(
            _repository(context, token, owner, repo)
            .get_pull(pull_number)
            .merge(**options)
        )
    }


def comments(context, *, token=None, owner, repo, issue_number):
    return {
        "response": _list(
            _repository(context, token, owner, repo)
            .get_issue(issue_number)
            .get_comments()
        )
    }


def add_comment(context, *, token=None, owner, repo, issue_number, body):
    return {
        "response": _raw(
            _repository(context, token, owner, repo)
            .get_issue(issue_number)
            .create_comment(body)
        )
    }


def ensure_comment(
    context, *, token=None, owner, repo, issue_number, body, operation_key=None
):
    issue = _repository(context, token, owner, repo).get_issue(issue_number)
    operation_key = _operation_key(context, operation_key)
    marker = f"<!-- runinator-operation:{operation_key} -->"
    previous = next(
        (comment for comment in issue.get_comments() if marker in comment.body), None
    )
    comment = previous or issue.create_comment(body + "\n\n" + marker)
    return {
        "created": previous is None,
        "operation_key": operation_key,
        "comment": comment.raw_data,
    }


def request_reviewers(
    context,
    *,
    token=None,
    owner,
    repo,
    pull_number,
    reviewers=None,
    team_reviewers=None,
):
    if not reviewers and not team_reviewers:
        raise errors.MISSING_REVIEWERS.error()
    pull = _repository(context, token, owner, repo).get_pull(pull_number)
    pull.create_review_request(
        reviewers=reviewers or [], team_reviewers=team_reviewers or []
    )
    pull.update()
    return {"response": pull.raw_data}


def add_assignees(context, *, token=None, owner, repo, issue_number, assignees):
    issue = _repository(context, token, owner, repo).get_issue(issue_number)
    issue.add_to_assignees(*assignees)
    return {"response": issue.raw_data}


def checks(context, *, token=None, owner, repo, ref):
    runs = _repository(context, token, owner, repo).get_commit(ref).get_check_runs()
    return {"response": {"total_count": runs.totalCount, "check_runs": _list(runs)}}


def checks_summary(context, *, token=None, owner, repo, ref):
    return _summarize(
        checks(context, token=token, owner=owner, repo=repo, ref=ref)["response"]
    )


def _summarize(raw):
    rows = raw["check_runs"]
    passed = pending = failed = 0
    for row in rows:
        conclusion = row.get("conclusion") or ""
        if conclusion in ("failure", "timed_out", "cancelled", "action_required"):
            failed += 1
        elif row.get("status") != "completed" or not conclusion:
            pending += 1
        elif conclusion in ("success", "neutral", "skipped"):
            passed += 1
        else:
            failed += 1
    return {
        "status": "failed"
        if failed
        else "pending"
        if pending or not rows
        else "passed",
        "passed": passed,
        "pending": pending,
        "failed": failed,
        "total": len(rows),
        "raw": raw,
    }


def exact_revision_check_summary(context, *, token=None, owner, repo, revision):
    raw = checks(context, token=token, owner=owner, repo=repo, ref=revision)["response"]
    if any(row.get("head_sha", revision) != revision for row in raw["check_runs"]):
        raise errors.REVISION_MISMATCH.error(f"expected {revision}")
    return {"revision": revision, **_summarize(raw)}


def dispatch(context, *, token=None, owner, repo, workflow_id, ref, inputs=None):
    _repository(context, token, owner, repo).get_workflow(workflow_id).create_dispatch(
        ref=ref, inputs=inputs or {}
    )
    return {"response": None}


def workflow_runs(
    context,
    *,
    token=None,
    owner,
    repo,
    branch=None,
    event=None,
    status=None,
    workflow_id=None,
):
    repository = _repository(context, token, owner, repo)
    source = (
        repository.get_workflow(workflow_id) if workflow_id is not None else repository
    )
    runs = source.get_workflow_runs(
        **{
            k: v
            for k, v in {"branch": branch, "event": event, "status": status}.items()
            if v is not None
        }
    )
    return {"response": {"total_count": runs.totalCount, "workflow_runs": _list(runs)}}


def rerun_workflow(context, *, token=None, owner, repo, run_id):
    _repository(context, token, owner, repo).get_workflow_run(run_id).rerun()
    return {"response": None}


def rerequest_check(context, *, token=None, owner, repo, check_run_id):
    _repository(context, token, owner, repo).get_check_run(check_run_id).rerequest()
    return {"response": None}


def _operation_key(context, value):
    try:
        return context.operation_key(value)
    except ValueError as error:
        raise errors.MISSING_OPERATION_KEY.error() from error
