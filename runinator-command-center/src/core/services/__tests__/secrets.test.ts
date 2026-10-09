import { expect, it, vi } from "vitest";
import { blankSecretDraft, createSecretsService } from "../secrets";
import type { AppService } from "../app";
import type { SecretsApi } from "../../api/ports/secrets";
import type { CredentialDetail, CredentialSummary } from "../../domain/models";
it("validates expiry before renaming an existing secret", async () => {
  const moveCredential = vi.fn();
  const saveCredential = vi.fn();
  const app = {
    runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
    setError: vi.fn(),
  } as unknown as AppService;
  const api = {
    moveCredential,
    saveCredential,
    fetchCredentials: () =>
      Promise.resolve([{ id: "one", scope: "old", name: "key", kind: "secret" }]),
  } as unknown as SecretsApi;
  const service = createSecretsService(app, api);
  await service.refreshSecrets();
  expect(
    await service.saveDraft({
      ...blankSecretDraft(),
      scope: "new",
      name: "key",
      secret: "value",
      expiresAt: "invalid",
    }),
  ).toBe(false);
  expect(moveCredential).not.toHaveBeenCalled();
  expect(saveCredential).not.toHaveBeenCalled();
});

it("discards credentials and config values from a cleared organization scope", async () => {
  const setting = { scope: "old", name: "config", kind: "config" } as CredentialSummary;
  let resolveList!: (value: CredentialSummary[]) => void;
  let resolveDetail!: (value: CredentialDetail) => void;
  const api = {
    fetchCredentials: () => new Promise<CredentialSummary[]>((resolve) => (resolveList = resolve)),
    fetchCredential: () => new Promise<CredentialDetail>((resolve) => (resolveDetail = resolve)),
  } as unknown as SecretsApi;
  const app = {
    runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
  } as unknown as AppService;
  const service = createSecretsService(app, api);
  const refresh = service.refreshSecrets();
  const load = service.loadConfigValue(setting);
  service.clearSecrets();
  resolveList([setting]);
  resolveDetail({ ...setting, value: "private", schema: {} });
  await Promise.all([refresh, load]);
  expect(service.getState()).toEqual({
    secrets: [],
    selectedSecretKey: "",
    configValues: {},
    configSchemas: {},
  });
});

it("keeps the latest list and config value when requests complete out of order", async () => {
  const setting = { scope: "scope", name: "config", kind: "config" } as CredentialSummary;
  let resolveList!: (value: CredentialSummary[]) => void;
  let resolveDetail!: (value: CredentialDetail) => void;
  const api = {
    fetchCredentials: vi
      .fn<SecretsApi["fetchCredentials"]>()
      .mockImplementationOnce(() => new Promise((resolve) => (resolveList = resolve)))
      .mockResolvedValue([setting]),
    fetchCredential: vi
      .fn<SecretsApi["fetchCredential"]>()
      .mockImplementationOnce(() => new Promise((resolve) => (resolveDetail = resolve)))
      .mockResolvedValue({ ...setting, value: "current", schema: {} }),
  } as unknown as SecretsApi;
  const app = {
    runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
  } as unknown as AppService;
  const service = createSecretsService(app, api);
  const staleRefresh = service.refreshSecrets();
  const staleLoad = service.loadConfigValue(setting);
  await Promise.all([service.refreshSecrets(), service.loadConfigValue(setting)]);
  resolveList([]);
  resolveDetail({ ...setting, value: "stale", schema: {} });
  await Promise.all([staleRefresh, staleLoad]);
  expect(service.getState().secrets).toEqual([setting]);
  expect(Object.values(service.getState().configValues)).toEqual(['"current"']);
});
