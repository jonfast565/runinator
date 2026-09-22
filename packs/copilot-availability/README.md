# GitHub Copilot availability

This pack defines the `github-default` execution profile and a small workflow that verifies the
`ai-command.copilot` action. Apply it explicitly with:

```bash
runinatorctl workflows apply packs/copilot-availability
```

Approve and refresh the profile on a desktop agent before running the workflow. The profile
publishes the GitHub CLI configuration used by Copilot's supported GitHub CLI authentication
fallback. For unattended automation, prefer a stored fine-grained GitHub token with the Copilot
Requests permission and bind it to the action's `token` parameter.

The Kubernetes worker contains a pinned Copilot CLI build and disables its automatic updater.
Run the pack's mocked checks without contacting GitHub:

```bash
runinatorctl workflows test packs/copilot-availability
```
