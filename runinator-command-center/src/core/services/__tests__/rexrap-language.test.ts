import { describe, expect, it, vi } from "vitest";
import type { RexrapLanguageApi } from "../../api/ports/rexrap-language";
import type { ProviderMetadata } from "../../domain/models";
import type { AppService } from "../app";
import { createRexRapLanguageService } from "../rexrap-language";

function fixture() {
  const api = {
    completeRexRap: vi.fn<RexrapLanguageApi["completeRexRap"]>().mockResolvedValue({
      replace_start_byte: 0,
      replace_end_byte: 0,
      items: [],
    }),
    hoverRexRap: vi.fn<RexrapLanguageApi["hoverRexRap"]>().mockResolvedValue(null),
    analyzeRexRap: vi.fn<RexrapLanguageApi["analyzeRexRap"]>(),
    formatRexRap: vi.fn<RexrapLanguageApi["formatRexRap"]>(),
    renderRexRapProgram: vi.fn<RexrapLanguageApi["renderRexRapProgram"]>(),
  } satisfies RexrapLanguageApi;
  return api;
}

const provider: ProviderMetadata = {
  name: "packages.demo.images@1",
  actions: [],
  metadata: { credential_scopes: [] },
};
const request = { source: "images.", cursor_byte: 7, providers: [], settings: [] };
const app = {} as AppService;

describe("REXRAP package version metadata", () => {
  it("injects the same exact-version contracts into completion and hover without changing callers", async () => {
    const api = fixture();
    const versions = [provider];
    const service = createRexRapLanguageService(app, api, () => versions);
    const ordinary = { ...provider, name: "http" };
    const caller = { ...request, providers: [ordinary] };
    await service.complete(caller);
    await service.hover(caller);
    expect(api.completeRexRap).toHaveBeenCalledWith({ ...caller, providers: [ordinary, provider] });
    expect(api.hoverRexRap).toHaveBeenCalledWith({ ...caller, providers: [ordinary, provider] });
    expect(caller.providers).toEqual([ordinary]);
  });

  it("uses newly published metadata on the next request and removes it when the scope clears", async () => {
    const api = fixture();
    let versions: ProviderMetadata[] = [];
    const service = createRexRapLanguageService(app, api, () => versions);
    await service.complete(request);
    versions = [provider];
    await service.complete(request);
    versions = [];
    await service.complete(request);
    expect(api.completeRexRap.mock.calls.map(([request]) => request.providers)).toEqual([
      [],
      [provider],
      [],
    ]);
  });

  it.each(["complete", "hover"] as const)(
    "discards %s responses after a scope change",
    async (operation) => {
      const api = fixture();
      let finish!: () => void;

      if (operation === "complete") {
        api.completeRexRap.mockImplementationOnce(
          () =>
            new Promise((resolve) => {
              finish = () => {
                resolve({ replace_start_byte: 0, replace_end_byte: 0, items: [] });
              };
            }),
        );
      } else {
        api.hoverRexRap.mockImplementationOnce(
          () =>
            new Promise((resolve) => {
              finish = () => {
                resolve(null);
              };
            }),
        );
      }

      let versions = [provider];
      const service = createRexRapLanguageService(app, api, () => versions);
      const pending = service[operation](request);
      versions = [];
      finish();
      await expect(pending).rejects.toThrow("metadata changed");
    },
  );

  it("supports caller-supplied offline metadata", async () => {
    const api = fixture();
    const service = createRexRapLanguageService(app, api);
    await service.complete({ ...request, providers: [provider] });
    expect(api.completeRexRap.mock.calls[0][0].providers).toEqual([provider]);
  });
});
