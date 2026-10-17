import { describe, expect, it } from "vitest";
import type { ActionAuthenticationAlternative } from "../../domain/models";
import { authenticationChoices, executionProfilesAvailable } from "../action-authentication";

const alternatives: ActionAuthenticationAlternative[] = [
  { kind: "secrets", parameters: ["token"] },
  { kind: "execution_profile" },
  { kind: "local_machine" },
];

const kinds = (options: { profilesAvailable: boolean; profileBound: boolean }) =>
  authenticationChoices(alternatives, options).map(({ alternative, index }) => [
    alternative.kind,
    index,
  ]);

describe("action authentication choices", () => {
  it("requires the execution_profiles runtime capability", () => {
    expect(executionProfilesAvailable(["execution_profiles", "organizations"])).toBe(true);
    expect(executionProfilesAvailable(["distributed_services"])).toBe(false);
  });

  it("offers execution profiles where the runtime serves them", () => {
    expect(kinds({ profilesAvailable: true, profileBound: false })).toEqual([
      ["secrets", 0],
      ["execution_profile", 1],
    ]);
  });

  it("hides execution profiles in runtimes without them, keeping original indexes", () => {
    expect(kinds({ profilesAvailable: false, profileBound: false })).toEqual([["secrets", 0]]);
  });

  it("keeps an existing profile binding visible so it can be replaced", () => {
    expect(kinds({ profilesAvailable: false, profileBound: true })).toEqual([
      ["secrets", 0],
      ["execution_profile", 1],
    ]);
  });
});
