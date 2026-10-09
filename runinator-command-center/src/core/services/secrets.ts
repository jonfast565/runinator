import { boundedIndex } from "../utils/selection";
import { defaultApi, type SecretsApi } from "../api/ports/secrets";

import type { CredentialSummary, SettingKind } from "../domain/models";
import { secretKey } from "../utils/secrets";
import { createStore } from "./event-bus";
import type { AppService } from "./app";

export interface SecretDraft {
  scope: string;
  name: string;
  secret: string;
  kind: SettingKind;
  schema: string;
  expiresAt: string;
}

export interface SecretsState {
  secrets: CredentialSummary[];
  configValues: Record<string, string>;
  configSchemas: Record<string, string>;
  selectedSecretKey: string;
}

export function blankSecretDraft(kind: SettingKind = "secret"): SecretDraft {
  return {
    scope: "",
    name: "",
    secret: "",
    kind,
    schema: "",
    expiresAt: "",
  };
}

export function createSecretsService(app: AppService, api: SecretsApi = defaultApi) {
  let generation = 0;
  let refreshRevision = 0;
  const configRevisions = new Map<string, number>();
  const store = createStore<SecretsState>({
    secrets: [],
    configValues: {},
    configSchemas: {},
    selectedSecretKey: "",
  });

  function selectedSecret(): CredentialSummary | null {
    const { secrets, selectedSecretKey } = store.getState();
    return secrets.find((secret) => secretKey(secret) === selectedSecretKey) ?? null;
  }

  function configEntries(): CredentialSummary[] {
    return store.getState().secrets.filter((secret) => (secret.kind ?? "secret") === "config");
  }

  function secretEntries(): CredentialSummary[] {
    return store.getState().secrets.filter((secret) => (secret.kind ?? "secret") === "secret");
  }

  function filteredSecrets(query: string): CredentialSummary[] {
    const { secrets } = store.getState();

    if (!query) {
      return secrets;
    }

    return secrets.filter((secret) =>
      [secret.scope, secret.name].some((value) => value.toLowerCase().includes(query)),
    );
  }

  function scopes(): string[] {
    return Array.from(new Set(store.getState().secrets.map((secret) => secret.scope))).sort();
  }

  function secretsForScopes(credentialScopes: string[]): CredentialSummary[] {
    const { secrets } = store.getState();

    if (credentialScopes.length === 0) {
      return secrets;
    }

    const allowed = new Set(credentialScopes);
    return secrets.filter((secret) => allowed.has(secret.scope));
  }

  function moveSecretSelection(delta: number, query: string) {
    const list = filteredSecrets(query);

    if (list.length === 0) {
      return;
    }

    const { selectedSecretKey } = store.getState();
    const current = list.findIndex((secret) => secretKey(secret) === selectedSecretKey);
    service.selectSecret(list[boundedIndex(current, delta, list.length)]);
  }

  const service = {
    ...store,
    selectedSecret,
    configEntries,
    secretEntries,
    filteredSecrets,
    scopes,
    secretsForScopes,
    moveSecretSelection,
    setSelectedSecretKey(key: string) {
      store.setState((state) => ({ ...state, selectedSecretKey: key }));
    },
    selectSecret(secret: CredentialSummary) {
      store.setState((state) => ({ ...state, selectedSecretKey: secretKey(secret) }));
    },
    clearSelection() {
      store.setState((state) => ({ ...state, selectedSecretKey: "" }));
    },
    async refreshSecrets() {
      const revision = ++refreshRevision;
      let secrets = await app
        .runOperation("Refreshing secrets", () => api.fetchCredentials(), { retryable: true })
        .catch(() => []);

      if (revision !== refreshRevision) {
        return;
      }

      secrets = [...secrets].sort(
        (left, right) =>
          left.scope.localeCompare(right.scope) || left.name.localeCompare(right.name),
      );

      let selectedSecretKey = store.getState().selectedSecretKey;

      if (selectedSecretKey && !secrets.some((secret) => secretKey(secret) === selectedSecretKey)) {
        selectedSecretKey = "";
      }

      if (!selectedSecretKey && secrets.length > 0) {
        selectedSecretKey = secretKey(secrets[0]);
      }

      store.setState((state) => ({
        ...state,
        secrets,
        selectedSecretKey,
      }));
    },
    clearSecrets() {
      generation += 1;
      refreshRevision += 1;
      configRevisions.clear();
      store.setState(() => ({
        secrets: [],
        configValues: {},
        configSchemas: {},
        selectedSecretKey: "",
      }));
    },
    async loadConfigValue(setting: CredentialSummary) {
      if ((setting.kind ?? "secret") !== "config") {
        return;
      }

      const key = secretKey(setting);
      const scopeGeneration = generation;
      const revision = (configRevisions.get(key) ?? 0) + 1;
      configRevisions.set(key, revision);
      const detail = await app.runOperation("Loading config value", () =>
        api.fetchCredential(setting.scope, setting.name, "config"),
      );

      if (scopeGeneration !== generation || revision !== configRevisions.get(key)) {
        return;
      }

      store.setState((state) => ({
        ...state,
        configValues: {
          ...state.configValues,
          [key]: formatConfigValue(detail.value),
        },
        configSchemas: {
          ...state.configSchemas,
          [key]: formatConfigValue(detail.schema),
        },
      }));
    },
    async loadConfigValues(settings: CredentialSummary[]) {
      await Promise.all(
        settings
          .filter((setting) => (setting.kind ?? "secret") === "config")
          .map((setting) => service.loadConfigValue(setting)),
      );
    },
    async saveDraft(draft: SecretDraft) {
      const scope = draft.scope.trim();
      const name = draft.name.trim();
      const kind = draft.kind;
      const label = kind === "config" ? "Config" : "Secret";

      if (!scope || !name || !draft.secret.trim()) {
        app.setError(`${label} scope, name, and value are required`);
        return false;
      }

      let value: unknown = draft.secret;
      let schema: unknown = undefined;

      if (kind === "config") {
        try {
          value = JSON.parse(draft.secret);
        } catch {
          app.setError("Config value must be valid JSON");
          return false;
        }

        if (draft.schema.trim()) {
          try {
            schema = JSON.parse(draft.schema);
          } catch {
            app.setError("Config schema must be valid JSON");
            return false;
          }
        }
      }

      let expiresAt: string | null = null;

      if (draft.expiresAt) {
        const parsed = new Date(draft.expiresAt);

        if (Number.isNaN(parsed.valueOf())) {
          app.setError("Secret expiry must be a valid date and time");
          return false;
        }

        expiresAt = parsed.toISOString();
      }

      const selected = selectedSecret();
      const selectedId = selected?.id;

      if (selectedId && (selected.scope !== scope || selected.name !== name)) {
        await app.runOperation(`Moving ${kind}`, () =>
          api.moveCredential(selectedId, scope, name, kind),
        );
      }

      await app.runOperation(`Saving ${kind}`, () =>
        api.saveCredential(scope, name, value, kind, schema, expiresAt),
      );
      store.setState((state) => ({
        ...state,
        selectedSecretKey: secretKey({ scope, name, kind }),
      }));

      app.setStatus(`${label} saved: ${scope}/${name}`);
      await service.refreshSecrets();
      return true;
    },
    async deleteSelectedSecret() {
      const secret = selectedSecret();

      if (!secret) {
        app.setError("No setting selected");
        return;
      }

      const kind = secret.kind ?? "secret";
      await app.runOperation(`Deleting ${kind}`, () =>
        api.deleteCredential(secret.scope, secret.name, kind),
      );
      app.setStatus(
        `${kind === "config" ? "Config" : "Secret"} deleted: ${secret.scope}/${secret.name}`,
      );
      store.setState((state) => ({ ...state, selectedSecretKey: "" }));
      await service.refreshSecrets();
    },
  };

  return service;
}

export type SecretsService = ReturnType<typeof createSecretsService>;

function formatConfigValue(value: unknown): string {
  if (value === undefined) {
    return "";
  }

  return JSON.stringify(value, null, 2);
}
