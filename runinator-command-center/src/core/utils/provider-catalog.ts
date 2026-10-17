import type { ActionMetadata, ProviderMetadata } from "../domain/models";

export interface ProviderCatalogMatch {
  provider: ProviderMetadata;
  actions: ActionMetadata[];
}

export interface ActionChoice {
  provider: string;
  // the provider name as an operator reads it: published packages drop the `packages.` prefix.
  providerLabel: string;
  action: ActionMetadata;
}

export interface ActionChoiceGroup {
  label: string;
  choices: ActionChoice[];
}

const PACKAGE_PROVIDER_PREFIX = "packages.";

export interface ProviderCatalogSummary {
  providers: number;
  actions: number;
  parameters: number;
  results: number;
  credentialScopes: number;
}

// Search the provider catalog as a contract, not just as a list of identifiers. Operators often
// know a credential scope, parameter, or result before they know which provider action owns it.
export function searchProviderCatalog(
  providers: ProviderMetadata[],
  query: string,
): ProviderCatalogMatch[] {
  const needle = query.trim().toLocaleLowerCase();

  if (!needle) {
    return providers.map((provider) => ({ provider, actions: provider.actions }));
  }

  return providers.flatMap((provider) => {
    const providerMatches = searchableProviderText(provider).some((value) =>
      includes(value, needle),
    );
    const actions = providerMatches
      ? provider.actions
      : provider.actions.filter((action) =>
          searchableActionText(action).some((value) => includes(value, needle)),
        );

    return providerMatches || actions.length ? [{ provider, actions }] : [];
  });
}

// Rank every provider action for the step editor's picker. Each query word must match the provider,
// function, or description; function-name hits rank above provider hits, which rank above prose.
// Built-in providers come before published packages, which is also the order a blank query lists.
export function rankActionChoices(
  providers: ProviderMetadata[],
  query: string,
): ActionChoiceGroup[] {
  const words = query.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
  const scored = providers.flatMap((provider) =>
    provider.actions.flatMap((action) => {
      const choice = actionChoice(provider.name, action);
      const score = choiceScore(choice, words);
      return score === null ? [] : [{ choice, score }];
    }),
  );

  scored.sort(
    (left, right) =>
      right.score - left.score ||
      left.choice.providerLabel.localeCompare(right.choice.providerLabel) ||
      left.choice.action.function_name.localeCompare(right.choice.action.function_name),
  );

  const builtIn = scored.filter(({ choice }) => !isPackageProvider(choice.provider));
  const packaged = scored.filter(({ choice }) => isPackageProvider(choice.provider));
  return [
    { label: "Built-in", choices: builtIn.map(({ choice }) => choice) },
    { label: "Published packages", choices: packaged.map(({ choice }) => choice) },
  ].filter((group) => group.choices.length);
}

export function actionChoice(provider: string, action: ActionMetadata): ActionChoice {
  return {
    provider,
    providerLabel: isPackageProvider(provider)
      ? provider.slice(PACKAGE_PROVIDER_PREFIX.length)
      : provider,
    action,
  };
}

function isPackageProvider(provider: string): boolean {
  return provider.startsWith(PACKAGE_PROVIDER_PREFIX);
}

function choiceScore(choice: ActionChoice, words: string[]): number | null {
  const functionName = choice.action.function_name.toLocaleLowerCase();
  const provider = choice.providerLabel.toLocaleLowerCase();
  const description = (choice.action.description ?? "").toLocaleLowerCase();
  let score = 0;

  for (const word of words) {
    if (functionName === word) {
      score += 8;
    } else if (functionName.startsWith(word)) {
      score += 6;
    } else if (functionName.includes(word)) {
      score += 4;
    } else if (provider === word || provider.split(/[.\-_]/).includes(word)) {
      score += 3;
    } else if (provider.includes(word)) {
      score += 2;
    } else if (description.includes(word)) {
      score += 1;
    } else {
      return null;
    }
  }

  return score;
}

export function summarizeProviderCatalog(providers: ProviderMetadata[]): ProviderCatalogSummary {
  const actions = providers.flatMap((provider) => provider.actions);
  const credentialScopes = new Set(
    providers.flatMap((provider) => [
      ...provider.metadata.credential_scopes,
      ...provider.actions.flatMap((action) => action.credential_scopes),
    ]),
  );

  return {
    providers: providers.length,
    actions: actions.length,
    parameters: actions.reduce((count, action) => count + action.parameters.length, 0),
    results: actions.reduce((count, action) => count + action.results.length, 0),
    credentialScopes: credentialScopes.size,
  };
}

function searchableProviderText(provider: ProviderMetadata): (string | null | undefined)[] {
  return [
    provider.name,
    provider.metadata.contract,
    provider.metadata.execution_profile,
    ...provider.metadata.credential_scopes,
  ];
}

function searchableActionText(action: ActionMetadata): (string | null | undefined)[] {
  return [
    action.function_name,
    action.description,
    ...action.credential_scopes,
    ...action.parameters.flatMap((parameter) => [
      parameter.name,
      parameter.label,
      parameter.description,
      JSON.stringify(parameter.type),
      JSON.stringify(parameter.credential_injections ?? []),
    ]),
    JSON.stringify(action.authentication ?? null),
    ...action.results.flatMap((result) => [
      result.name,
      result.label,
      result.description,
      JSON.stringify(result.type),
    ]),
  ];
}

function includes(value: string | null | undefined, needle: string): boolean {
  return value?.toLocaleLowerCase().includes(needle) ?? false;
}
