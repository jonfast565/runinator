use super::*;

pub enum GitHubOperation {
    Repository {
        repository: String,
    },
    PullRequests {
        repository: String,
        state: String,
        head: Option<String>,
        per_page: u32,
        page: u32,
    },
    CreatePull {
        repository: String,
        title: String,
        head: String,
        base: String,
        body: String,
    },
    UpdatePull {
        repository: String,
        number: i64,
        title: String,
        base: String,
        body: String,
    },
    Reviews {
        repository: String,
        pull_number: String,
    },
    MergePull {
        repository: String,
        pull_number: String,
        body: Value,
    },
    IssueComments {
        repository: String,
        issue_number: String,
        per_page: u32,
        page: u32,
    },
    /// Conversation comments across every issue and pull request in a repository, newest first.
    /// Polling needs one repository-wide call; the per-issue listing would cost one call per pull
    /// request and exhaust the hourly quota on a busy repository.
    RepositoryIssueComments {
        repository: String,
        per_page: u32,
        page: u32,
    },
    AddComment {
        repository: String,
        issue_number: String,
        body: String,
    },
    RequestReviewers {
        repository: String,
        pull_number: String,
        reviewers: Vec<String>,
        team_reviewers: Vec<String>,
    },
    AddAssignees {
        repository: String,
        issue_number: String,
        assignees: Vec<String>,
    },
    CheckRuns {
        repository: String,
        git_ref: String,
        per_page: Option<u32>,
        page: Option<u32>,
    },
    DispatchWorkflow {
        repository: String,
        workflow_id: String,
        git_ref: String,
        inputs: Value,
    },
    WorkflowRuns {
        repository: String,
        workflow_id: Option<String>,
        branch: Option<String>,
        event: Option<String>,
        status: Option<String>,
        per_page: Option<u32>,
        page: Option<u32>,
    },
    RerunWorkflow {
        repository: String,
        run_id: String,
    },
    RerequestCheck {
        repository: String,
        check_run_id: String,
    },
    Commits {
        repository: String,
        since: Option<String>,
        per_page: u32,
        page: u32,
    },
}

impl GitHubOperation {
    /// Whether the operation's request carries a `page` parameter, and so can be walked page by
    /// page. An operation that ignores `page` returns the same body for every page number, which a
    /// generic page walk reads as a full page and keeps requesting: identical items repeat until
    /// the page budget trips, and the budget surfaces as a hard error that retains the checkpoint.
    /// Declaring it here keeps the answer with the request that decides it.
    pub fn paginates(&self) -> bool {
        use GitHubOperation::*;
        matches!(
            self,
            PullRequests { .. }
                | IssueComments { .. }
                | RepositoryIssueComments { .. }
                | CheckRuns { .. }
                | WorkflowRuns { .. }
                | Commits { .. }
        )
    }

    /// The operation's variant name, for diagnostics that have to say which call was refused.
    pub fn name(&self) -> &'static str {
        use GitHubOperation::*;
        match self {
            Repository { .. } => "Repository",
            PullRequests { .. } => "PullRequests",
            CreatePull { .. } => "CreatePull",
            UpdatePull { .. } => "UpdatePull",
            Reviews { .. } => "Reviews",
            MergePull { .. } => "MergePull",
            IssueComments { .. } => "IssueComments",
            RepositoryIssueComments { .. } => "RepositoryIssueComments",
            AddComment { .. } => "AddComment",
            RequestReviewers { .. } => "RequestReviewers",
            AddAssignees { .. } => "AddAssignees",
            CheckRuns { .. } => "CheckRuns",
            DispatchWorkflow { .. } => "DispatchWorkflow",
            WorkflowRuns { .. } => "WorkflowRuns",
            RerunWorkflow { .. } => "RerunWorkflow",
            RerequestCheck { .. } => "RerequestCheck",
            Commits { .. } => "Commits",
        }
    }

    pub(super) fn request(self) -> RequestSpec {
        use GitHubOperation::*;
        match self {
            Repository { repository } => get(format!("/repos/{repository}")),
            PullRequests {
                repository,
                state,
                head,
                per_page,
                page,
            } => {
                let mut request = get(format!("/repos/{repository}/pulls"));
                request.query.extend([
                    ("state".into(), state),
                    ("sort".into(), "updated".into()),
                    ("direction".into(), "desc".into()),
                    ("per_page".into(), per_page.to_string()),
                    ("page".into(), page.to_string()),
                ]);
                if let Some(head) = head {
                    request.query.push(("head".into(), head));
                }
                request
            }
            CreatePull {
                repository,
                title,
                head,
                base,
                body,
            } => post(
                format!("/repos/{repository}/pulls"),
                json!({ "title": title, "head": head, "base": base, "body": body }),
            ),
            UpdatePull {
                repository,
                number,
                title,
                base,
                body,
            } => request(
                Method::PATCH,
                format!("/repos/{repository}/pulls/{number}"),
                Some(json!({ "title": title, "base": base, "body": body })),
            ),
            Reviews {
                repository,
                pull_number,
            } => get(format!("/repos/{repository}/pulls/{pull_number}/reviews")),
            MergePull {
                repository,
                pull_number,
                body,
            } => request(
                Method::PUT,
                format!("/repos/{repository}/pulls/{pull_number}/merge"),
                Some(body),
            ),
            IssueComments {
                repository,
                issue_number,
                per_page,
                page,
            } => {
                let mut request = get(format!(
                    "/repos/{repository}/issues/{issue_number}/comments"
                ));
                request.query.extend([
                    ("per_page".into(), per_page.to_string()),
                    ("page".into(), page.to_string()),
                ]);
                request
            }
            RepositoryIssueComments {
                repository,
                per_page,
                page,
            } => {
                let mut request = get(format!("/repos/{repository}/issues/comments"));
                request.query.extend([
                    ("sort".into(), "updated".into()),
                    ("direction".into(), "desc".into()),
                    ("per_page".into(), per_page.to_string()),
                    ("page".into(), page.to_string()),
                ]);
                request
            }
            AddComment {
                repository,
                issue_number,
                body,
            } => post(
                format!("/repos/{repository}/issues/{issue_number}/comments"),
                json!({ "body": body }),
            ),
            RequestReviewers {
                repository,
                pull_number,
                reviewers,
                team_reviewers,
            } => post(
                format!("/repos/{repository}/pulls/{pull_number}/requested_reviewers"),
                json!({ "reviewers": reviewers, "team_reviewers": team_reviewers }),
            ),
            AddAssignees {
                repository,
                issue_number,
                assignees,
            } => post(
                format!("/repos/{repository}/issues/{issue_number}/assignees"),
                json!({ "assignees": assignees }),
            ),
            CheckRuns {
                repository,
                git_ref,
                per_page,
                page,
            } => {
                let mut request = get(format!("/repos/{repository}/commits/{git_ref}/check-runs"));
                if let Some(value) = per_page {
                    request.query.push(("per_page".into(), value.to_string()));
                }
                if let Some(value) = page {
                    request.query.push(("page".into(), value.to_string()));
                }
                request
            }
            DispatchWorkflow {
                repository,
                workflow_id,
                git_ref,
                inputs,
            } => post(
                format!("/repos/{repository}/actions/workflows/{workflow_id}/dispatches"),
                json!({ "ref": git_ref, "inputs": inputs }),
            ),
            WorkflowRuns {
                repository,
                workflow_id,
                branch,
                event,
                status,
                per_page,
                page,
            } => {
                let path = workflow_id.map_or_else(
                    || format!("/repos/{repository}/actions/runs"),
                    |workflow| format!("/repos/{repository}/actions/workflows/{workflow}/runs"),
                );
                let mut request = get(path);
                for (name, value) in [("branch", branch), ("event", event), ("status", status)] {
                    if let Some(value) = value {
                        request.query.push((name.into(), value));
                    }
                }
                if let Some(value) = per_page {
                    request.query.push(("per_page".into(), value.to_string()));
                }
                if let Some(value) = page {
                    request.query.push(("page".into(), value.to_string()));
                }
                request
            }
            RerunWorkflow { repository, run_id } => post(
                format!("/repos/{repository}/actions/runs/{run_id}/rerun"),
                json!({}),
            ),
            RerequestCheck {
                repository,
                check_run_id,
            } => post(
                format!("/repos/{repository}/check-runs/{check_run_id}/rerequest"),
                json!({}),
            ),
            Commits {
                repository,
                since,
                per_page,
                page,
            } => {
                let mut request = get(format!("/repos/{repository}/commits"));
                request.query.extend([
                    ("per_page".into(), per_page.to_string()),
                    ("page".into(), page.to_string()),
                ]);
                if let Some(since) = since {
                    request.query.push(("since".into(), since));
                }
                request
            }
        }
    }
}
