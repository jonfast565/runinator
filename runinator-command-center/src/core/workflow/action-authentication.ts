import type { RuntimeCapability } from "../api/commandCenterApi";
import type { ActionAuthenticationAlternative } from "../domain/models";

export interface AuthenticationChoice {
  alternative: ActionAuthenticationAlternative;
  index: number;
}

/** Execution profiles are only served when the runtime advertises the capability. */
export function executionProfilesAvailable(capabilities: readonly RuntimeCapability[]): boolean {
  return capabilities.includes("execution_profiles");
}

/**
 * Selectable authentication methods for an action. Host logins are implicit, and execution
 * profiles are offered only where the runtime serves them, unless the step already binds one.
 */
export function authenticationChoices(
  alternatives: readonly ActionAuthenticationAlternative[],
  options: { profilesAvailable: boolean; profileBound: boolean },
): AuthenticationChoice[] {
  return alternatives
    .map((alternative, index) => ({ alternative, index }))
    .filter(({ alternative }) => {
      if (alternative.kind === "local_machine") {
        return false;
      }

      if (alternative.kind !== "execution_profile") {
        return true;
      }

      return options.profilesAvailable || options.profileBound;
    });
}
