import { expect, it, vi } from "vitest";
import { blankSecretDraft, createSecretsService } from "../secrets";
import type { AppService } from "../app";
import type { SecretsApi } from "../../api/ports/secrets";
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
    fetchCredentials: async () => [{ id: "one", scope: "old", name: "key", kind: "secret" }],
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
