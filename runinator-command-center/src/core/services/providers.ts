import { defaultApi, type ProvidersApi } from "../api/ports/providers";

import type { ProviderMetadata } from "../domain/models";
import { errorMessage } from "../utils/format";
import { createStore } from "./event-bus";

export interface ProvidersState {
  providers: ProviderMetadata[];
  loading: boolean;
  error: string | null;
  focusedProvider: string;
  focusedAction: string;
}

export function createProvidersService(api: ProvidersApi = defaultApi) {
  let revision = 0;
  const store = createStore<ProvidersState>({
    providers: [],
    loading: false,
    error: null,
    focusedProvider: "",
    focusedAction: "",
  });

  const service = {
    ...store,
    focusProviderAction(provider: string, action = "") {
      store.setState((state) => ({
        ...state,
        focusedProvider: provider,
        focusedAction: action,
      }));
    },
    async fetchProviders() {
      const requestRevision = ++revision;
      store.setState((state) => ({ ...state, loading: true, error: null }));

      try {
        const response = await api.fetchProviders();

        if (requestRevision !== revision) {
          return;
        }

        const providers = response
          .map(normalizeProvider)
          .filter((provider) => provider.name)
          .sort((left, right) => left.name.localeCompare(right.name));
        store.setState((state) => ({ ...state, providers, loading: false }));
      } catch (err) {
        if (requestRevision !== revision) {
          return;
        }

        store.setState((state) => ({
          ...state,
          error: errorMessage(err) || "Failed to fetch providers",
          loading: false,
        }));
      }
    },
    clearProviders() {
      revision += 1;
      store.setState(() => ({
        providers: [],
        error: null,
        loading: false,
        focusedProvider: "",
        focusedAction: "",
      }));
    },
  };

  return service;
}

export type ProvidersService = ReturnType<typeof createProvidersService>;

function normalizeProvider(provider: ProviderMetadata): ProviderMetadata {
  return {
    name: provider.name,
    actions: [...provider.actions]
      .map((action) => ({
        ...action,
        parameters: action.parameters,
        results: action.results,
      }))
      .sort((left, right) => left.function_name.localeCompare(right.function_name)),
    metadata: {
      credential_scopes: provider.metadata.credential_scopes,
      contract: provider.metadata.contract ?? null,
      execution_profile: provider.metadata.execution_profile ?? "unsupported",
    },
  };
}
