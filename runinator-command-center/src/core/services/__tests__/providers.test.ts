import { describe, expect, it, vi } from "vitest";
import { createProvidersService } from "../providers";
import type { ProviderMetadata } from "../../domain/models";
const provider: ProviderMetadata = {
  name: "std",
  metadata: { credential_scopes: [] },
  actions: [],
};
describe("provider contract refresh scope", () => {
  it("does not restore a cleared scope from a late response", async () => {
    let resolve!: (providers: ProviderMetadata[]) => void;
    const service = createProvidersService({
      fetchProviders: () =>
        new Promise((done) => {
          resolve = done;
        }),
    });
    const pending = service.fetchProviders();
    service.clearProviders();
    resolve([provider]);
    await pending;
    expect(service.getState().providers).toEqual([]);
  });
  it("discards a superseded response", async () => {
    let resolve!: (providers: ProviderMetadata[]) => void;
    const fetchProviders = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise((done) => {
            resolve = done;
          }),
      )
      .mockResolvedValueOnce([]);
    const service = createProvidersService({ fetchProviders });
    const first = service.fetchProviders();
    await service.fetchProviders();
    resolve([provider]);
    await first;
    expect(service.getState().providers).toEqual([]);
  });
});
