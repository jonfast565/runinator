import { describe, expect, it } from "vitest";
import type { ActionMetadata, ProviderMetadata } from "../../domain/models";
import { rankActionChoices } from "../provider-catalog";

function action(function_name: string, description = ""): ActionMetadata {
  return { function_name, description, parameters: [], results: [], credential_scopes: [] };
}

function provider(name: string, actions: ActionMetadata[]): ProviderMetadata {
  return { name, actions, metadata: { credential_scopes: [] } };
}

const providers = [
  provider("packages.runinator.builtin.slack", [action("send_message", "Post to a channel")]),
  provider("slack", [action("send_message", "Post to a channel"), action("search_messages")]),
  provider("std", [action("uuid", "Generate a UUID"), action("http_get", "Fetch a URL")]),
  provider("email", [action("send", "Send an email message")]),
];

function flat(query: string): string[] {
  return rankActionChoices(providers, query).flatMap((group) =>
    group.choices.map((choice) => `${choice.providerLabel}.${choice.action.function_name}`),
  );
}

describe("rankActionChoices", () => {
  it("lists built-ins before published packages with the package prefix dropped", () => {
    const groups = rankActionChoices(providers, "");

    expect(groups.map((group) => group.label)).toEqual(["Built-in", "Published packages"]);
    expect(groups[1].choices[0].providerLabel).toBe("runinator.builtin.slack");
    expect(groups[1].choices[0].provider).toBe("packages.runinator.builtin.slack");
  });

  it("ranks function-name matches above provider and description matches", () => {
    expect(flat("send")).toEqual([
      "email.send",
      "slack.send_message",
      "runinator.builtin.slack.send_message",
    ]);
  });

  it("requires every word to match across provider, function, and description", () => {
    expect(flat("slack search")).toEqual(["slack.search_messages"]);
    expect(flat("url fetch")).toEqual(["std.http_get"]);
    expect(flat("slack uuid")).toEqual([]);
  });

  it("finds an action by its provider alone", () => {
    expect(flat("std")).toEqual(["std.http_get", "std.uuid"]);
  });
});
