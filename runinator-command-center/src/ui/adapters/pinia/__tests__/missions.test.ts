import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useMissionsStore } from "../missions";
import { useAppStore } from "../app";

vi.mock("../../../../core/services/missions", () => ({
  fetchMissionPipelines: vi.fn(),
  fetchMissions: vi.fn(),
  fetchMissionDetail: vi.fn(),
  sendMissionIntent: vi.fn(),
  sendMissionSteering: vi.fn(),
  startMission: vi.fn(),
}));

import { fetchMissionPipelines, fetchMissions } from "../../../../core/services/missions";

describe("Tasks connection recovery", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    vi.mocked(fetchMissions).mockResolvedValue([]);
    vi.mocked(fetchMissionPipelines).mockResolvedValue([]);
    const app = useAppStore();
    app.initialLoading = false;
    app.setServiceUrl("http://127.0.0.1:8080/");
  });

  it("shows an outage for native pipeline failures and recovers after a successful refresh", async () => {
    const missions = useMissionsStore();
    const app = useAppStore();
    vi.mocked(fetchMissionPipelines).mockRejectedValueOnce(
      "error sending request for url (http://127.0.0.1:8080/pipelines)",
    );
    await missions.refresh();
    expect(missions.error).toBe(
      "Cannot reach Runinator. Tasks will refresh when the connection returns.",
    );
    expect(app.showOutageBanner).toBe(true);
    await missions.refresh();
    expect(missions.error).toBeNull();
    expect(app.showOutageBanner).toBe(false);
  });

  it("does not let a late failed request overwrite a newer successful refresh", async () => {
    let fail!: (error: unknown) => void;
    vi.mocked(fetchMissionPipelines).mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          fail = reject;
        }),
    );
    const missions = useMissionsStore();
    const earlier = missions.refresh();
    await missions.refresh();
    fail("error sending request for url (http://127.0.0.1:8080/pipelines)");
    await earlier;
    expect(missions.error).toBeNull();
    expect(useAppStore().backendReachable).toBe(true);
    expect(missions.loading).toBe(false);
  });
});
