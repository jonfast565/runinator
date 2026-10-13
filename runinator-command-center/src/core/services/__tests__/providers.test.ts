import { describe, expect, it, vi } from "vitest";
import { bindProviderScope, createProvidersService } from "../providers";
import { createAppService } from "../app";
import type { ProviderMetadata } from "../../domain/models";
const provider: ProviderMetadata = {
  name: "std",
  metadata: { credential_scopes: [] },
  actions: [],
};
describe("provider contract refresh scope", () => {
  it("clears both contract caches and pending reads when the endpoint changes", async () => {
    let resolve!: (providers: ProviderMetadata[]) => void;
    const service = createProvidersService({
      fetchProviders: () =>
        new Promise((done) => {
          resolve = done;
        }),
      fetchRexRapPackageVersions: () => Promise.resolve([provider]),
    });
    const app = createAppService();
    const unbind = bindProviderScope(app, service);
    const pending = service.fetchProviders();
    app.setState((state) => ({ ...state, serviceUrl: "https://other.test" }));
    resolve([provider]);
    await pending;
    expect(service.getState().providers).toEqual([]);
    expect(service.getState().packageVersions).toEqual([]);
    unbind();
  });
  it("does not restore a cleared scope from a late response", async () => {
    let resolve!: (providers: ProviderMetadata[]) => void;
    const service = createProvidersService({
      fetchRexRapPackageVersions: () => Promise.resolve([provider]),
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
    expect(service.getState().packageVersions).toEqual([]);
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
    const service = createProvidersService({
      fetchProviders,
      fetchRexRapPackageVersions: () => Promise.resolve([]),
    });
    const first = service.fetchProviders();
    await service.fetchProviders();
    resolve([provider]);
    await first;
    expect(service.getState().providers).toEqual([]);
  });
  it("retains version contracts on an offline refresh and clears them with the scope", async () => {
    const fetchRexRapPackageVersions = vi
      .fn()
      .mockResolvedValueOnce([provider])
      .mockRejectedValueOnce(new Error("offline"));
    const service = createProvidersService({
      fetchProviders: () => Promise.resolve([]),
      fetchRexRapPackageVersions,
    });
    await service.fetchProviders();
    await service.fetchProviders();
    expect(service.getState().packageVersions).toEqual([
      {
        ...provider,
        metadata: { credential_scopes: [], contract: null, execution_profile: "unsupported" },
      },
    ]);
    expect(service.getState().error).toBe("offline");
    service.clearProviders();
    expect(service.getState().packageVersions).toEqual([]);
  });
});
