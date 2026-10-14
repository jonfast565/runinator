import { beforeEach, describe, expect, it, vi } from "vitest";
import { setCommandRuntime } from "../runtime";
import { apiBaseUrl, invokeViaHttp, wsBaseUrl } from "../httpRuntime";
import {
  addOrchestrationAlias,
  addTeamMember,
  cancelPipelineRun,
  cancelWorkflowRun,
  clearConsoleSession,
  createApiKey,
  createPersonalApiKey,
  createUser,
  deleteOrg,
  deleteOrchestrationAlias,
  deliverSignal,
  fetchEnumCatalogs,
  fetchNodeKinds,
  fetchOrchestrationAliases,
  fetchStarterPacks,
  fetchTriggerKinds,
  fetchWorkflowRun,
  downloadPackageArtifact,
  importPackArchive,
  installStarterPack,
  listTeamMembers,
  listCurrentSessions,
  revokeOtherSessions,
  requestRunInterrupt,
  renderRexRapProgram,
  rotateApiKey,
  saveWorkflowBundle,
  updateApiKey,
  updateCurrentUser,
  updateOrg,
  updateTeam,
} from "../commandCenterApi";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("command center catalog metadata API", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockResolvedValue([]);
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    setCommandRuntime({
      isTauri: () => true,
      invoke: (name, args) => invoke(name, args),
      wsBaseUrl: () => "http://127.0.0.1:8080",
      apiBaseUrl: () => "/api",
    });
  });

  it("requests node kinds", async () => {
    await fetchNodeKinds();
    expect(invoke).toHaveBeenCalledWith("fetch_node_kinds", undefined);
  });

  it("preserves shared HTTP source bytes without changing binary data", async () => {
    vi.mocked(invoke).mockResolvedValue(new Uint8Array([0, 255, 128]).buffer);
    expect(new Uint8Array(await downloadPackageArtifact("sha256:abc"))).toEqual(
      new Uint8Array([0, 255, 128]),
    );
    expect(invoke).toHaveBeenCalledWith("download_package_artifact", { digest: "sha256:abc" });
  });

  it("requests trigger kinds", async () => {
    await fetchTriggerKinds();
    expect(invoke).toHaveBeenCalledWith("fetch_trigger_kinds", undefined);
  });

  it("requests enum catalogs", async () => {
    await fetchEnumCatalogs();
    expect(invoke).toHaveBeenCalledWith("fetch_enum_catalogs", undefined);
  });

  it("renders retained invocation source through the shared REXRAP command", async () => {
    vi.mocked(invoke).mockResolvedValue("compute {\n    return 1\n}");
    const program = [{ $return: 1 }];

    await renderRexRapProgram(program);

    expect(invoke).toHaveBeenCalledWith("render_rexrap_program", { program });
  });

  it("passes managed-run override audit fields through the shared command runtime", async () => {
    vi.mocked(invoke).mockResolvedValue({ success: true, message: "accepted" });

    await cancelPipelineRun("pipeline-run-1", {
      reason: "recover a wedged executor",
      idempotencyKey: "pipeline-override-1",
    });
    await cancelWorkflowRun("workflow-run-1", {
      reason: "contain a provider incident",
      idempotencyKey: "workflow-override-1",
    });

    expect(invoke).toHaveBeenCalledWith("cancel_pipeline_run", {
      pipelineRunId: "pipeline-run-1",
      overrideReason: "recover a wedged executor",
      idempotencyKey: "pipeline-override-1",
    });
    expect(invoke).toHaveBeenCalledWith("cancel_workflow_run", {
      workflowRunId: "workflow-run-1",
      overrideReason: "contain a provider incident",
      idempotencyKey: "workflow-override-1",
    });
  });

  it("projects canonical VM records into a display timeline", async () => {
    vi.mocked(invoke).mockImplementation((name) => {
      const responses: Record<string, unknown> = {
        fetch_workflow_run: {
          run: {
            id: "run-1",
            workflow_id: "workflow-1",
            status: "succeeded",
            created_at: "",
            started_at: null,
            finished_at: "",
          },
          nodes: [],
        },
        fetch_workflow_continuations: [],
        fetch_workflow_effects: [
          {
            version: 1,
            id: "effect-1",
            workflow_run_id: "run-1",
            continuation_id: "continuation-1",
            sequence: 0,
            attempt: 0,
            node_id: "publish",
            timeline_category: "orchestration",
            request: { type: "action", workspace_affinity: { key: "repo" } },
            status: "succeeded",
            created_at: 0,
            updated_at: 0,
            finished_at: 1,
          },
        ],
        fetch_workflow_effect_output: [
          {
            event_id: "workspace-phase-1",
            effect_id: "effect-1",
            workflow_run_id: "run-1",
            continuation_id: "continuation-1",
            attempt: 0,
            timeline_category: "system",
            output: {
              type: "chunk",
              stream: "runinator.workspace",
              content: JSON.stringify({
                phase: "workspace.restore.materialize",
                status: "succeeded",
                started_at: "1970-01-01T00:00:00.000Z",
                finished_at: "1970-01-01T00:00:01.000Z",
                duration_ms: 1000,
                details: {},
              }),
            },
          },
        ],
        fetch_workflow_journal: [
          {
            version: 1,
            id: "journal-1",
            workflow_run_id: "run-1",
            sequence: 1,
            continuation_id: "continuation-1",
            timeline_category: "user",
            entry: { type: "node_entered", continuation_id: "continuation-1", node_id: "config" },
            created_at: 0,
          },
          {
            version: 1,
            id: "journal-2",
            workflow_run_id: "run-1",
            sequence: 2,
            continuation_id: "continuation-1",
            timeline_category: "user",
            entry: { type: "node_entered", continuation_id: "continuation-1", node_id: "publish" },
            created_at: 1,
          },
          {
            version: 1,
            id: "journal-requested",
            workflow_run_id: "run-1",
            sequence: 3,
            continuation_id: "continuation-1",
            effect_id: "effect-1",
            timeline_category: "user",
            entry: { type: "effect_requested", effect_id: "effect-1", instruction_pointer: 7 },
            created_at: 1,
          },
        ],
        // The continuation has moved to end. This used to overwrite the effect's true node.
        fetch_workflow_cursors: [
          {
            continuation_id: "continuation-1",
            instruction_pointer: 99,
            node_id: "end",
            status: "succeeded",
          },
        ],
      };

      if (name === "fetch_workflow_run") {
        return Promise.resolve({
          ...(responses.fetch_workflow_run as Record<string, unknown>),
          continuations: responses.fetch_workflow_continuations,
          effects: responses.fetch_workflow_effects,
          journal: responses.fetch_workflow_journal,
          cursors: responses.fetch_workflow_cursors,
          effect_output: responses.fetch_workflow_effect_output,
        });
      }

      return Promise.resolve(responses[name]);
    });

    const detail = await fetchWorkflowRun("run-1");

    expect(detail.timeline).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ node_id: "config", status: "succeeded" }),
        expect.objectContaining({
          id: "effect-1",
          node_id: "publish",
          status: "succeeded",
          timeline_category: "orchestration",
          state: expect.objectContaining({
            effect_id: "effect-1",
          }),
        }),
      ]),
    );
    expect(detail.timeline.filter((node) => node.node_id === "publish")).toHaveLength(2);
  });
});

describe("command center permissions API in web mode", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubGlobal("window", {});
    setCommandRuntime({
      isTauri: () => false,
      invoke: invokeViaHttp,
      wsBaseUrl,
      apiBaseUrl,
    });
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue({
        ok: true,
        status: 200,
        json: vi.fn().mockResolvedValue({}),
      }),
    );
  });

  it("maps user creation to the users endpoint", async () => {
    await createUser({
      username: "ada",
      password: "secret",
      email: "ada@example.com",
      platform_role: "admin",
    });

    expect(fetch).toHaveBeenCalledWith(
      "/api/users",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({
          username: "ada",
          password: "secret",
          email: "ada@example.com",
          platform_role: "admin",
        }),
      }),
    );
  });

  it("maps self-service profile, session, and scoped key operations", async () => {
    await updateCurrentUser({ email: null });
    expect(fetch).toHaveBeenLastCalledWith(
      "/api/auth/me",
      expect.objectContaining({ method: "PATCH", body: JSON.stringify({ email: null }) }),
    );

    await listCurrentSessions();
    expect(fetch).toHaveBeenLastCalledWith(
      "/api/auth/sessions",
      expect.objectContaining({ method: "GET" }),
    );

    await revokeOtherSessions();
    expect(fetch).toHaveBeenLastCalledWith(
      "/api/auth/sessions/revoke-others",
      expect.objectContaining({ method: "POST" }),
    );

    await createPersonalApiKey({
      name: "automation",
      org_id: "org-1",
      action_ceiling: ["view"],
      expires_at: null,
    });
    expect(fetch).toHaveBeenLastCalledWith(
      "/api/auth/me/api-keys",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({
          name: "automation",
          org_id: "org-1",
          action_ceiling: ["view"],
          expires_at: null,
        }),
      }),
    );
  });

  it("clears persisted console state without deleting the session", async () => {
    await clearConsoleSession("00000000-0000-0000-0000-000000000001");

    expect(fetch).toHaveBeenCalledWith(
      "/api/console/sessions/00000000-0000-0000-0000-000000000001/clear",
      expect.objectContaining({ method: "POST" }),
    );
  });

  it("keeps VM-native run detail when fetching in web mode", async () => {
    vi.mocked(fetch).mockResolvedValueOnce({
      ok: true,
      status: 200,
      json: vi.fn().mockResolvedValue({
        run: { id: "run-debug", status: "debug_paused" },
        continuations: [],
        effects: [],
        journal: [],
        cursors: [],
        effect_output: [],
      }),
    } as unknown as Response);

    await expect(
      invokeViaHttp("fetch_workflow_run", { workflowRunId: "run-debug" }),
    ).resolves.toEqual({
      run: { id: "run-debug", status: "debug_paused" },
      continuations: [],
      effects: [],
      journal: [],
      cursors: [],
      effect_output: [],
    });
  });

  it("uploads a compiled pack archive with its overwrite choice", async () => {
    const bytes = new Uint8Array([0x50, 0x4b, 0x03, 0x04]).buffer;

    await importPackArchive(bytes, true);

    expect(fetch).toHaveBeenCalledWith(
      "/api/packs/import?overwrite=true",
      expect.objectContaining({
        method: "POST",
        body: bytes,
        headers: expect.objectContaining({ "content-type": "application/zip" }),
      }),
    );
  });

  it("lists and installs an embedded starter pack", async () => {
    await fetchStarterPacks();
    await installStarterPack("ai-missions");

    expect(fetch).toHaveBeenNthCalledWith(
      1,
      "/api/starter-packs",
      expect.objectContaining({ method: "GET" }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      2,
      "/api/starter-packs/ai-missions/install",
      expect.objectContaining({ method: "POST", body: JSON.stringify({}) }),
    );
  });

  it("wraps a workflow bundle in a compiled pack zip", async () => {
    vi.mocked(fetch)
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: vi.fn().mockResolvedValue({
          workflows: { workflows: [{ id: "workflow-1" }], triggers: [] },
          secrets: { secrets: [] },
          pipelines: [],
        }),
      } as unknown as Response)
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: vi.fn().mockResolvedValue({ workflows: [{ id: "workflow-1" }], triggers: [] }),
      } as unknown as Response);

    await saveWorkflowBundle({ workflows: [], triggers: [] });

    expect(fetch).toHaveBeenNthCalledWith(
      1,
      "/api/packs/import?overwrite=true",
      expect.objectContaining({
        method: "POST",
        body: expect.any(Blob),
        headers: expect.objectContaining({ "content-type": "application/zip" }),
      }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      2,
      "/api/workflows/workflow-1/export",
      expect.objectContaining({ headers: {} }),
    );
  });

  it("maps team rename and membership endpoints", async () => {
    await updateTeam("00000000-0000-0000-0000-000000000001", "platform");
    await addTeamMember(
      "00000000-0000-0000-0000-000000000001",
      "00000000-0000-0000-0000-000000000002",
      "member",
    );
    await listTeamMembers("00000000-0000-0000-0000-000000000001");

    expect(fetch).toHaveBeenNthCalledWith(
      1,
      "/api/teams/00000000-0000-0000-0000-000000000001",
      expect.objectContaining({
        method: "PATCH",
        body: JSON.stringify({ name: "platform" }),
      }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      2,
      "/api/teams/00000000-0000-0000-0000-000000000001/members",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({ user_id: "00000000-0000-0000-0000-000000000002", role: "member" }),
      }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      3,
      "/api/teams/00000000-0000-0000-0000-000000000001/members",
      expect.objectContaining({ method: "GET" }),
    );
  });

  it("maps organization rename to its scoped PATCH endpoint", async () => {
    const orgId = "00000000-0000-0000-0000-000000000001";

    await updateOrg(orgId, "Runinator Labs");

    expect(fetch).toHaveBeenCalledWith(
      `/api/orgs/${orgId}`,
      expect.objectContaining({
        method: "PATCH",
        body: JSON.stringify({ name: "Runinator Labs" }),
        headers: expect.objectContaining({ "x-org-id": orgId }),
      }),
    );
  });

  it("maps organization deletion to its scoped DELETE endpoint", async () => {
    const orgId = "00000000-0000-0000-0000-000000000001";

    await deleteOrg(orgId);

    expect(fetch).toHaveBeenCalledWith(
      `/api/orgs/${orgId}`,
      expect.objectContaining({
        method: "DELETE",
        headers: expect.objectContaining({ "x-org-id": orgId }),
      }),
    );
  });

  it("maps api key lifecycle endpoints", async () => {
    await createApiKey({
      name: "deploy",
      principal_kind: "user",
      principal_id: "00000000-0000-0000-0000-000000000002",
      action_ceiling: [],
      expires_at: null,
    });
    await updateApiKey("00000000-0000-0000-0000-000000000003", {
      name: "deploy renamed",
      expires_at: null,
      disabled: false,
    });
    await rotateApiKey("00000000-0000-0000-0000-000000000003");

    expect(fetch).toHaveBeenNthCalledWith(
      1,
      "/api/api_keys",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({
          name: "deploy",
          principal_kind: "user",
          principal_id: "00000000-0000-0000-0000-000000000002",
          action_ceiling: [],
          expires_at: null,
        }),
      }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      2,
      "/api/api_keys/00000000-0000-0000-0000-000000000003",
      expect.objectContaining({
        method: "PATCH",
        body: JSON.stringify({
          name: "deploy renamed",
          expires_at: null,
          disabled: false,
        }),
      }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      3,
      "/api/api_keys/00000000-0000-0000-0000-000000000003/rotate",
      expect.objectContaining({ method: "POST" }),
    );
  });
});

describe("run side-channel endpoints in web mode", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubGlobal("window", {});
    setCommandRuntime({
      isTauri: () => false,
      invoke: invokeViaHttp,
      wsBaseUrl,
      apiBaseUrl,
    });
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue({
        ok: true,
        status: 200,
        json: vi.fn().mockResolvedValue({}),
      }),
    );
  });

  it("posts an interrupt request with its optional fields", async () => {
    await requestRunInterrupt(
      "00000000-0000-0000-0000-000000000080",
      "external",
      { why: "manual" },
      "00000000-0000-0000-0000-000000000081",
    );

    expect(fetch).toHaveBeenCalledWith(
      "/api/workflow_runs/00000000-0000-0000-0000-000000000080/interrupts",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({
          source: "external",
          payload: { why: "manual" },
          continuation_id: "00000000-0000-0000-0000-000000000081",
        }),
      }),
    );
  });

  /** signals had a tauri command but no http descriptor, so the web build threw on delivery. */
  it("posts a signal delivery", async () => {
    await deliverSignal("00000000-0000-0000-0000-000000000080", "approved", { by: "ada" });

    expect(fetch).toHaveBeenCalledWith(
      "/api/workflow_runs/00000000-0000-0000-0000-000000000080/signals",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({ name: "approved", payload: { by: "ada" } }),
      }),
    );
  });

  it("maps the orchestration correlation alias lifecycle", async () => {
    const orchestrationId = "00000000-0000-0000-0000-000000000090";
    const aliasId = "00000000-0000-0000-0000-000000000091";

    await fetchOrchestrationAliases(orchestrationId);
    await addOrchestrationAlias(orchestrationId, "github", "pull-requests", "octo/repo#42");
    await deleteOrchestrationAlias(orchestrationId, aliasId);

    expect(fetch).toHaveBeenNthCalledWith(
      1,
      `/api/orchestrations/${orchestrationId}/aliases`,
      expect.objectContaining({ method: "GET" }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      2,
      `/api/orchestrations/${orchestrationId}/aliases`,
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({
          source: "github",
          scope: "pull-requests",
          correlation_key: "octo/repo#42",
        }),
      }),
    );
    expect(fetch).toHaveBeenNthCalledWith(
      3,
      `/api/orchestrations/${orchestrationId}/aliases/${aliasId}`,
      expect.objectContaining({ method: "DELETE" }),
    );
  });
});
