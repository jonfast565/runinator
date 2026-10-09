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

export function createRexRapLanguageService(app: AppService, api: RexrapLanguageApi = defaultApi) {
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
      return api.completeRexRap(request);
    },
    hover(request: RexRapHoverRequest) {
      return api.hoverRexRap(request);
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
