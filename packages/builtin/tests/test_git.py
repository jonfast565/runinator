import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from helpers import RecordingContext, provider
from runinator_sdk import ProviderError

GIT = provider("git")


class LocalProcessContext(RecordingContext):
    def exec(self, argv, cwd=None, *, environment=None, remove_environment=()):
        variables = dict(os.environ)
        for name in remove_environment:
            variables.pop(name, None)
        variables.update(environment or {})
        result = subprocess.run(
            argv,
            cwd=cwd,
            env=variables,
            capture_output=True,
            text=True,
            timeout=self.deadline_seconds,
            check=False,
        )
        if result.returncode:
            raise RuntimeError(result.stderr.strip())
        return {
            "stdout": result.stdout,
            "stderr": result.stderr,
            "status": result.returncode,
        }


class GitTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        self.repo = self.root / "repo"
        self.context = LocalProcessContext(self.root / "artifacts")
        self.context.exec(["git", "init", "--initial-branch=main", str(self.repo)])
        self.context.exec(
            ["git", "config", "user.email", "fixture@example.com"], cwd=str(self.repo)
        )
        self.context.exec(["git", "config", "user.name", "Fixture"], cwd=str(self.repo))
        (self.repo / "file.txt").write_text("initial\n")
        GIT.commit(self.context, workspace=str(self.repo), message="initial")
        self.initial = GIT.capture_revision(self.context, workspace=str(self.repo))[
            "sha"
        ]

    def tearDown(self):
        self.directory.cleanup()

    def test_attempt_worktree_reconciliation_revision_guard_and_cleanup(self):
        workspace = self.root / "attempt"
        workspace.mkdir()
        context = LocalProcessContext(
            self.root / "artifacts", workspace_path=str(workspace)
        )
        created = GIT.attempt_worktree(
            context, repo=str(self.repo), branch="candidate", base_ref="main"
        )
        self.assertEqual(created["workspace"], str(workspace))
        repeated = GIT.attempt_worktree(
            context, repo=str(self.repo), branch="candidate"
        )
        self.assertIn("already matched", repeated["stdout"])
        with self.assertRaises(ProviderError) as raised:
            GIT.attempt_worktree(context, repo=str(self.repo), branch="other")
        self.assertEqual(raised.exception.code, "GIT006")
        (workspace / "file.txt").write_text("candidate\n")
        GIT.commit(context, workspace=str(workspace), message="candidate")
        revision = GIT.capture_revision(context)
        promoted = GIT.promote_revision(
            context,
            repo=str(self.repo),
            candidate_sha=revision["sha"],
            target_ref="refs/heads/promoted",
            expected_target_sha=None,
        )
        self.assertEqual(promoted["candidate_sha"], revision["sha"])
        self.assertIsNone(promoted["previous_target_sha"])
        again = GIT.promote_revision(
            context,
            repo=str(self.repo),
            candidate_sha=revision["sha"],
            target_ref="refs/heads/promoted",
            expected_target_sha="obsolete",
        )
        self.assertEqual(again["previous_target_sha"], revision["sha"])
        with self.assertRaises(ProviderError) as raised:
            GIT.promote_revision(
                context,
                repo=str(self.repo),
                candidate_sha=revision["sha"],
                target_ref="refs/heads/main",
                expected_target_sha="obsolete",
            )
        self.assertEqual(raised.exception.code, "GIT007")
        GIT.cleanup(context, repo=str(self.repo), path=str(workspace))
        missing = GIT.cleanup(context, repo=str(self.repo), path=str(workspace))
        self.assertIn("already absent", missing["stdout"])

    def test_checkout_uses_affinity_and_rejects_wrong_origin(self):
        workspace = self.root / "checkout"
        workspace.mkdir()
        context = LocalProcessContext(
            self.root / "artifacts", workspace_path=str(workspace)
        )
        ready = GIT.prepare_checkout(
            context, repository=str(self.repo), revision=self.initial
        )
        self.assertEqual(ready["workspace"], str(workspace))
        self.assertEqual(ready["sha"], self.initial)
        self.assertEqual(
            GIT.prepare_checkout(
                context, repository=str(self.repo), revision=self.initial
            ),
            ready,
        )
        with self.assertRaises(ProviderError) as raised:
            GIT.prepare_checkout(context, repository="another", revision=self.initial)
        self.assertEqual(raised.exception.code, "GIT006")
        with self.assertRaises(ProviderError):
            GIT.prepare_checkout(
                self.context, repository=str(self.repo), revision=self.initial
            )

    def test_archive_patch_stays_in_artifact_directory_and_preserves_bytes(self):
        (self.repo / "file.txt").write_text("changed\n")
        result = GIT.archive_patch(
            self.context, workspace=str(self.repo), name="../candidate.patch"
        )
        path = Path(result["patch_path"])
        self.assertTrue(path.is_relative_to(self.root / "artifacts"))
        self.assertIn("+changed", path.read_text())
        self.assertTrue(result["dirty"])
        self.assertEqual(self.context.events[-2]["mime_type"], "text/x-diff")
        self.assertEqual(
            self.context.events[-2]["metadata"],
            {"provider": "git", "sha": self.initial},
        )


if __name__ == "__main__":
    unittest.main()
