import { expect, it, vi } from "vitest";
import { createResourcesService } from "../resources";
import type { AppService } from "../app";
import type { ResourcesApi } from "../../api/ports/resources";
it("keeps the selection and records after a failed deletion", async () => {
  const setError = vi.fn();
  const app = {
    runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
    setError,
    normalizedSearch: "",
  } as unknown as AppService;
  const fetchResourceRecords = vi.fn();
  const api = {
    deleteAutomationEvent: vi.fn().mockRejectedValue({ message: "denied" }),
    fetchResourceRecords,
  } as unknown as ResourcesApi;
  const service = createResourcesService(app, api);
  const record = { id: "one" };
  service.setSelectedResourceEndpoint("automation_events");
  service.setResourceRecords([record]);
  service.setSelectedResourceRecord(record);
  await service.deleteSelected({ confirm: () => true, prompt: () => null });
  expect(service.getState().resourceRecords).toEqual([record]);
  expect(service.getState().selectedResourceRecord).toBe(record);
  expect(fetchResourceRecords).not.toHaveBeenCalled();
  expect(setError).toHaveBeenCalledWith("denied");
});

it("ignores a refresh from an endpoint that is no longer selected", async () => {
  let resolve!: (records: { id: string }[]) => void;
  const api = {
    fetchResourceRecords: () =>
      new Promise<{ id: string }[]>((done) => {
        resolve = done;
      }),
  } as unknown as ResourcesApi;
  const app = {
    runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
    normalizedSearch: "",
  } as unknown as AppService;
  const service = createResourcesService(app, api);
  const refresh = service.refreshResources();
  service.setSelectedResourceEndpoint("approvals");
  resolve([{ id: "old" }]);
  await refresh;
  expect(service.getState().resourceRecords).toEqual([]);
});
