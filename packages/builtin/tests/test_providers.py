import base64
import csv
import importlib.util
import inspect
import json
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import httpx
from helpers import BUILTINS, RecordingContext, provider
from runinator_sdk import Context, ProviderError, describe, invoke

HTTP = provider("http")
GITHUB = provider("github")
JIRA = provider("jira")
SLACK = provider("slack")
EMAIL = provider("email")
AWS = provider("aws")
GH_CLI = provider("github_cli")
GIT = provider("git")
APPROVAL = provider("approval")


class ManifestTests(unittest.TestCase):
    def test_every_python_action_has_a_single_matching_manifest_contract(self):
        for folder in sorted(BUILTINS.iterdir()):
            if not (folder / "actions.py").is_file():
                continue
            with self.subTest(provider=folder.name):
                manifest = json.loads((folder / "runinator-package.json").read_text())
                self.assertEqual(manifest["runtime"]["runtime"], "python3.14.7")
                implementation = provider(folder.name)
                errors_module = getattr(implementation, "errors", None)
                previous = {
                    name: sys.modules.get(name) for name in ("implementation", "errors")
                }
                sys.modules["implementation"] = implementation
                if errors_module is not None:
                    sys.modules["errors"] = errors_module
                else:
                    spec = importlib.util.spec_from_file_location(
                        "errors", folder / "errors.py"
                    )
                    errors_module = importlib.util.module_from_spec(spec)
                    spec.loader.exec_module(errors_module)
                    sys.modules["errors"] = errors_module
                try:
                    spec = importlib.util.spec_from_file_location(
                        "actions", folder / "actions.py"
                    )
                    actions = importlib.util.module_from_spec(spec)
                    spec.loader.exec_module(actions)
                    described = describe(
                        actions,
                        name=manifest["name"],
                        namespace=manifest["namespace"],
                        provider_name=manifest["provider"]["name"],
                    )
                    self.assertEqual(
                        described["provider"]["actions"],
                        sorted(
                            manifest["provider"]["actions"],
                            key=lambda item: item["function_name"],
                        ),
                    )
                    for action in manifest["provider"]["actions"]:
                        exported = getattr(actions, action["function_name"])
                        signature = inspect.signature(exported)
                        self.assertIsNot(
                            signature.return_annotation, inspect.Signature.empty
                        )
                        for parameter in signature.parameters.values():
                            self.assertNotIn(
                                parameter.kind,
                                (parameter.VAR_KEYWORD, parameter.VAR_POSITIONAL),
                            )
                            self.assertIsNot(
                                parameter.annotation, inspect.Parameter.empty
                            )

                        def value(ty):
                            return (
                                {
                                    "string": "fixture",
                                    "integer": 1,
                                    "number": 1.5,
                                    "boolean": True,
                                    "any": {},
                                    "array": [],
                                    "map": {},
                                    "struct": {},
                                }.get(ty["type"])
                                if ty["type"] not in ("enum", "union")
                                else ty["values"][0]
                                if ty["type"] == "enum"
                                else value(ty["variants"][0])
                            )

                        inputs = {
                            parameter["name"]: value(parameter["type"])
                            for parameter in action["parameters"]
                            if parameter["required"]
                        }
                        with patch.object(
                            implementation, action["function_name"], return_value={}
                        ) as called:
                            self.assertEqual(
                                invoke(
                                    exported,
                                    {"input": inputs, "context": {"request": {}}},
                                ),
                                {},
                            )
                            self.assertIsInstance(called.call_args.args[0], Context)
                            for parameter in action["parameters"]:
                                wire_name = parameter["name"]
                                argument_name = (
                                    "from_" if wire_name == "from" else wire_name
                                )
                                self.assertIn(argument_name, called.call_args.kwargs)
                                self.assertEqual(
                                    called.call_args.kwargs[argument_name],
                                    inputs.get(
                                        wire_name, parameter.get("default_value")
                                    ),
                                )
                        fn = getattr(implementation, action["function_name"])
                        signature = inspect.signature(fn)
                        declared = {
                            "from_"
                            if parameter["name"] == "from"
                            else parameter["name"]
                            for parameter in action["parameters"]
                        }
                        actual = set(signature.parameters) - {"context"}
                        self.assertEqual(declared, actual)
                    exports = {export["name"]: export for export in manifest["exports"]}
                    for action in manifest["provider"]["actions"]:
                        self.assertEqual(
                            exports[action["function_name"]]["input"],
                            action["parameters"],
                        )
                        self.assertEqual(
                            exports[action["function_name"]]["output"],
                            action["results"],
                        )
                finally:
                    for name, module in previous.items():
                        if module is None:
                            sys.modules.pop(name, None)
                        else:
                            sys.modules[name] = module


class HttpTests(unittest.TestCase):
    def request(self, handler, **parameters):
        client = httpx.Client
        with (
            patch.dict(os.environ, {"RUNINATOR_HTTP_ALLOWED_HOSTS": "service.test"}),
            patch.object(
                HTTP.httpx,
                "Client",
                side_effect=lambda **args: client(
                    transport=httpx.MockTransport(handler), **args
                ),
            ),
        ):
            return HTTP.request(
                RecordingContext(
                    credential_injections={
                        "headers": {"Authorization": "Bearer fixture"}
                    }
                ),
                method="POST",
                url="https://service.test/path",
                **parameters,
            )

    def test_request_formats_credentials_json_and_binary_response(self):
        requests = []

        def handler(request):
            requests.append(request)
            return httpx.Response(200, json={"done": True})

        result = self.request(handler, body={"count": 2}, query={"a": "b"})
        self.assertTrue(result["response"]["body"]["done"])
        self.assertEqual(requests[0].headers["authorization"], "Bearer fixture")
        self.assertEqual(json.loads(requests[0].content), {"count": 2})
        binary = self.request(
            lambda request: httpx.Response(200, content=b"\xff\x00"),
            body=base64.b64encode(b"\x01").decode(),
            body_format="bytes",
        )
        self.assertEqual(
            binary["response"]["body"], {"encoding": "base64", "base64": "/wA="}
        )

    def test_status_json_limits_and_forbidden_targets_have_native_codes(self):
        for handler, code in [
            (lambda req: httpx.Response(409, text="conflict"), "HTTP004"),
            (
                lambda req: httpx.Response(
                    200, text="invalid", headers={"Content-Type": "application/json"}
                ),
                "HTTP005",
            ),
        ]:
            with self.assertRaises(ProviderError) as raised:
                self.request(handler)
            self.assertEqual(raised.exception.code, code)
        with patch.object(HTTP, "MAX_RESPONSE_BYTES", 2):
            with self.assertRaises(ProviderError) as raised:
                self.request(lambda req: httpx.Response(200, content=b"too large"))
            self.assertEqual(raised.exception.code, "HTTP005")
        with patch.dict(os.environ, {"RUNINATOR_HTTP_ALLOWED_HOSTS": ""}):
            with self.assertRaises(ProviderError) as raised:
                HTTP._validate_target("http://127.0.0.1/")
            self.assertEqual(raised.exception.code, "HTTP002")

    def test_redirects_validate_every_target(self):
        calls = []

        def handler(request):
            calls.append(str(request.url))
            return httpx.Response(302, headers={"location": "http://127.0.0.1/private"})

        result = self.request(handler, follow_redirects=True, expect_status=[302])
        self.assertEqual(result["response"]["status"], 302)
        self.assertEqual(calls, ["https://service.test/path"])


class ReconciliationTests(unittest.TestCase):
    def test_github_comment_and_pr_markers_reconcile(self):
        context = RecordingContext(idempotency_key="operation-1")
        issue = Mock()
        previous = types.SimpleNamespace(
            body="Body\n\n<!-- runinator-operation:operation-1 -->", raw_data={"id": 3}
        )
        issue.get_comments.return_value = [previous]
        repository = Mock()
        repository.get_issue.return_value = issue
        pull = Mock()
        pull.number = 4
        pull.html_url = "https://example.test/pr/4"
        pull.head.ref = "feature"
        pull.head.sha = "abc123"
        pull.raw_data = {"number": 4}
        repository.get_pulls.return_value = [pull]
        with patch.object(GITHUB, "_repository", return_value=repository):
            result = GITHUB.ensure_comment(
                context, owner="org", repo="repo", issue_number=1, body="Body"
            )
            self.assertFalse(result["created"])
            issue.create_comment.assert_not_called()
            pull_result = GITHUB.ensure_pr(
                context,
                owner="org",
                repo="repo",
                title="Title",
                head="feature",
                body="Body",
            )
            self.assertEqual(pull_result["head"], {"ref": "feature", "sha": "abc123"})
            self.assertIn(
                "<!-- runinator-operation:operation-1 -->",
                pull.edit.call_args.kwargs["body"],
            )
        with self.assertRaises(ProviderError) as raised:
            GITHUB.request_reviewers(context, owner="org", repo="repo", pull_number=1)
        self.assertEqual(raised.exception.code, "GITHUB005")

    def test_exact_revision_check_summary_rejects_other_commits(self):
        with patch.object(
            GITHUB,
            "checks",
            return_value={
                "response": {
                    "check_runs": [
                        {
                            "head_sha": "other",
                            "status": "completed",
                            "conclusion": "success",
                        }
                    ]
                }
            },
        ):
            with self.assertRaises(ProviderError) as raised:
                GITHUB.exact_revision_check_summary(
                    RecordingContext(), revision="expected", owner="org", repo="repo"
                )
            self.assertEqual(raised.exception.code, "GITHUB007")
        self.assertEqual(GITHUB._summarize({"check_runs": []})["status"], "pending")

    def test_jira_adf_comments_images_and_transition_marker(self):
        body = {
            "type": "doc",
            "content": [
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "Hello"},
                        {"type": "hardBreak"},
                        {"type": "mention", "attrs": {"text": "@reader"}},
                    ],
                },
                {
                    "type": "mediaSingle",
                    "content": [{"type": "media", "attrs": {"alt": "screenshot"}}],
                },
            ],
        }
        comment = types.SimpleNamespace(
            raw={
                "id": "1",
                "created": "today",
                "author": {"displayName": "Reader"},
                "body": body,
            }
        )
        client = Mock()
        client.comments.return_value = [comment]
        attachment = {
            "id": "7",
            "filename": "../screen.png",
            "mimeType": "image/png",
            "content": "https://jira.test/image",
        }
        client.issue.return_value = types.SimpleNamespace(
            raw={
                "fields": {
                    "attachment": [attachment],
                    "status": {"id": "1", "name": "Open"},
                }
            }
        )
        client.attachment.return_value.get.return_value = b"PNG fixture"
        client.transition_issue.return_value = {}
        with (
            tempfile.TemporaryDirectory() as directory,
            patch.object(JIRA, "_client", return_value=client),
        ):
            context = RecordingContext(directory, idempotency_key="operation-2")
            result = JIRA.comments(
                context, base_url="https://jira.test", token="fixture", key="ISSUE-1"
            )
            self.assertEqual(result["key"], "ISSUE-1")
            self.assertIn("Hello\n@reader", result["text"])
            self.assertEqual(result["image_count"], 1)
            self.assertTrue(Path(result["images"][0]["path"]).is_relative_to(directory))
            self.assertEqual(context.events[0]["metadata"]["provider"], "JIRA")
            JIRA.ensure_transition(
                context,
                base_url="https://jira.test",
                token="fixture",
                key="ISSUE-1",
                transition_id="2",
                target_status="Done",
            )
            document = client.transition_issue.call_args.kwargs["comment"]
            self.assertIn("[runinator-operation:operation-2]", json.dumps(document))


class ClientTests(unittest.TestCase):
    def test_slack_raw_response_and_interaction_receipt(self):
        client = Mock()
        client.chat_postMessage.return_value.data = {
            "ok": True,
            "channel": "C1",
            "ts": "1.2",
            "extra": "preserved",
        }
        with patch.object(SLACK, "WebClient", return_value=client):
            response = SLACK.send_message(
                RecordingContext(),
                token="fixture",
                channel="C1",
                text="Body",
                team_id="T1",
            )
        self.assertEqual(
            response["interaction_receipt"],
            {"source": "slack:T1", "scope": "C1", "correlation_key": "1.2"},
        )
        self.assertEqual(response["extra"], "preserved")

    def test_notifications_return_service_id_and_smtp_failure_does_not_fake_success(
        self,
    ):
        response = Mock()
        response.json.return_value = {"id": "notification-7"}
        client = Mock()
        client.post.return_value = response
        with (
            patch.dict(os.environ, {"RUNINATOR_SERVICE_URL": "https://runinator.test"}),
            patch.object(EMAIL.httpx, "Client") as factory,
        ):
            factory.return_value.__enter__.return_value = client
            result = EMAIL.notify(
                RecordingContext(run_id="run-7"), title="Title", body="Body"
            )
        self.assertEqual(
            result, {"notification_id": "notification-7", "title": "Title"}
        )
        self.assertEqual(
            client.post.call_args.kwargs["json"]["workflow_run_id"], "run-7"
        )
        with (
            patch.object(
                EMAIL.smtplib, "SMTP", side_effect=OSError("fixture send failed")
            ),
            self.assertRaises(OSError),
        ):
            EMAIL.send(
                RecordingContext(),
                to="reader@example.com",
                from_="sender@example.com",
                subject="Subject",
                smtp_host="smtp.test",
            )

    def test_github_cli_allowed_commands_env_and_json_payload(self):
        context = RecordingContext()
        object.__setattr__(
            context,
            "exec",
            Mock(return_value={"stdout": '{"done":true}', "stderr": ""}),
        )
        result = GH_CLI.api(
            context,
            endpoint="repos/org/repo",
            method=" post ",
            body={"value": 2},
            token="fixture",
            paginate=True,
        )
        self.assertEqual(result, {"response": {"done": True}})
        args = context.exec.call_args.args[0]
        self.assertIn("--slurp", args)
        self.assertEqual(
            context.exec.call_args.kwargs["environment"]["GH_TOKEN"], "fixture"
        )
        for family in ("auth", "api", "config", "extension", "gist", "status"):
            with self.assertRaises(ProviderError) as raised:
                GH_CLI.run(context, args=[family])
            self.assertEqual(raised.exception.code, "GITHUBCLI003")

    def test_aws_query_pagination_typed_values_exact_exports(self):
        client = Mock()
        client.query.side_effect = [
            {
                "Items": [
                    {
                        "id": {"N": "12345678901234567890.12345678"},
                        "blob": {"B": b"\x00\xff"},
                    }
                ],
                "LastEvaluatedKey": {"id": {"N": "1"}},
            },
            {"Items": [{"id": {"N": "2"}, "flag": {"BOOL": True}}]},
        ]
        with (
            tempfile.TemporaryDirectory() as directory,
            patch.object(AWS.boto3, "client", return_value=client),
        ):
            context = RecordingContext(directory)
            result = AWS.dynamo_dump(
                context,
                table_name="Table",
                dump_folder=directory,
                format="csv",
                key_condition_expression="id=:id",
                expression_attribute_values={":id": {"N": 1}},
                consistent_read=True,
            )
            with Path(result["artifact"]["uri"]).open(newline="") as handle:
                rows = list(csv.reader(handle))
            self.assertEqual(
                rows,
                [
                    ["blob", "flag", "id"],
                    ["AP8=", "", "12345678901234567890.12345678"],
                    ["", "true", "2"],
                ],
            )
            self.assertEqual(result["artifact"]["metadata"]["query_type"], "query")
            self.assertEqual(
                client.query.call_args.kwargs["ExclusiveStartKey"], {"id": {"N": "1"}}
            )
            self.assertEqual(
                client.query.call_args.kwargs["ExpressionAttributeValues"],
                {":id": {"N": "1"}},
            )
            client.close.assert_called_once()

    def test_approval_defaults(self):
        self.assertEqual(
            APPROVAL.request(RecordingContext()),
            {"approval_type": "generic", "prompt": "Approval required", "metadata": {}},
        )


if __name__ == "__main__":
    unittest.main()
