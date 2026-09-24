import { invoke } from "@tauri-apps/api/core";

export interface PersonalSource {
  repository: string;
  revision: string;
  dirty: boolean;
}

export interface PersonalAgentReadiness {
  installed: boolean;
  git_installed: boolean;
  authentication: "ready" | "unknown";
}

export function choosePersonalSource(): Promise<PersonalSource | null> {
  return invoke<PersonalSource | null>("choose_personal_source");
}

export function personalAgentReadiness(agent: string): Promise<PersonalAgentReadiness> {
  return invoke<PersonalAgentReadiness>("personal_agent_readiness", { agent });
}
