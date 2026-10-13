import { defaultApi, type RexrapLanguageApi } from "../api/ports/rexrap-language";

import type {
  CredentialSummary,
  ProviderMetadata,
  RexRapCompletionRequest,
  RexRapDocumentKind,
  RexRapDiagnostic,
  RexRapHoverRequest,
  RexRapSettingRef,
} from "../domain/models";
import type { AppService } from "./app";

const EMPTY_PACKAGE_VERSIONS: ProviderMetadata[] = [];

export function createRexRapLanguageService(
  app: AppService,
  api: RexrapLanguageApi = defaultApi,
  packageVersions: () => ProviderMetadata[] = () => EMPTY_PACKAGE_VERSIONS,
) {
  async function withPackageVersions<Request extends { providers: ProviderMetadata[] }, Response>(
    request: Request,
    operation: (request: Request) => Promise<Response>,
  ): Promise<Response> {
    const versions = packageVersions();
    const providers = new Map(request.providers.map((provider) => [provider.name, provider]));

    for (const provider of versions) {
      providers.set(provider.name, provider);
    }

    const response = await operation({ ...request, providers: [...providers.values()] });

    if (versions !== packageVersions()) {
      throw new Error("REXRAP metadata changed while the request was running.");
    }

    return response;
  }

  return {
    analyze(source: string, sourcePath?: string | null, document: RexRapDocumentKind = "workflow") {
      return app.runOperation("Analyzing REXRAP", () =>
        api.analyzeRexRap(source, sourcePath, document),
      );
    },
    format(source: string, document: RexRapDocumentKind = "workflow") {
      return app.runOperation("Formatting REXRAP", () => api.formatRexRap(source, document));
    },
    complete(request: RexRapCompletionRequest) {
      return withPackageVersions(request, api.completeRexRap);
    },
    hover(request: RexRapHoverRequest) {
      return withPackageVersions(request, api.hoverRexRap);
    },
    analyzeSilent(
      source: string,
      sourcePath?: string | null,
      document: RexRapDocumentKind = "workflow",
    ): Promise<RexRapDiagnostic[]> {
      return api.analyzeRexRap(source, sourcePath, document);
    },
    formatSilent(source: string, document: RexRapDocumentKind = "workflow"): Promise<string> {
      return api.formatRexRap(source, document);
    },
    renderProgram(program: unknown): Promise<string> {
      return api.renderRexRapProgram(program);
    },
  };
}

export type RexRapLanguageService = ReturnType<typeof createRexRapLanguageService>;

export function settingRefsFromCredentials(settings: CredentialSummary[]): RexRapSettingRef[] {
  return settings.map((setting) => ({
    scope: setting.scope,
    name: setting.name,
    kind: setting.kind ?? "secret",
  }));
}

export type { ProviderMetadata, RexRapDiagnostic };
