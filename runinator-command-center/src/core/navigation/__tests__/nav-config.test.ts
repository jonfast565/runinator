import { describe, expect, it } from "vitest";
import type { Action } from "../../domain/models";
import { navSectionForTab, navSections, visibleNavSections } from "../nav-config";

function labels(sections: ReturnType<typeof visibleNavSections>): string[] {
  return sections.flatMap((section) => section.items.map((item) => item.tab));
}

describe("visibleNavSections", () => {
  it("gives every page prescriptive guidance", () => {
    for (const item of navSections.flatMap((section) => section.items)) {
      expect(item.description.trim(), item.tab).not.toBe("");
    }
  });

  it("hides action-gated tabs when the action is absent", () => {
    const tabs = labels(
      visibleNavSections({ can: () => false, isDesktop: true, isPlatformScope: false }),
    );

    // gated admin/secrets tabs are hidden...
    expect(tabs).not.toContain("AdminSettings");
    expect(tabs).not.toContain("Permissions");
    expect(tabs).not.toContain("AuditLog");
    expect(tabs).not.toContain("DeadLetters");
    expect(tabs).not.toContain("Secrets");
    expect(tabs).not.toContain("Configs");
    // ...while ungated tabs remain.
    expect(tabs).toContain("Workflows");
    expect(tabs).toContain("Runs");
  });

  it("shows a tab exactly when its required action is held", () => {
    const held = new Set<Action>(["audit:read"]);
    const tabs = labels(
      visibleNavSections({
        can: (action) => held.has(action),
        isDesktop: true,
        isPlatformScope: false,
      }),
    );

    expect(tabs).toContain("AuditLog");
    expect(tabs).not.toContain("Permissions");
  });

  it("shows every gated tab when all actions are held (e.g. auth disabled)", () => {
    const tabs = labels(
      visibleNavSections({ can: () => true, isDesktop: true, isPlatformScope: true }),
    );

    expect(tabs).toContain("AdminSettings");
    expect(tabs).toContain("Permissions");
    expect(tabs).toContain("Secrets");
  });

  it("hides platform-only tabs while an organization scope is active", () => {
    const tabs = labels(
      visibleNavSections({ can: () => true, isDesktop: true, isPlatformScope: false }),
    );

    expect(tabs).not.toContain("Permissions");
  });

  it("gives personal mode the shared layout without collaborative pages", () => {
    const sections = visibleNavSections({
      can: () => true,
      isDesktop: true,
      isPlatformScope: true,
      capabilities: [],
    });
    const tabs = labels(sections);

    // personal mode keeps the shared section layout; it only loses collaborative pages.
    expect(sections.map((section) => section.label).slice(0, 3)).toEqual([
      "Agents",
      "Scheduling",
      "Workflows & pipelines",
    ]);
    expect(sections[0]?.items.map((item) => item.tab)).toEqual(["Missions"]);
    expect(tabs).not.toContain("ExecutionProfiles");
    expect(tabs).not.toContain("Replicas");
    expect(tabs).not.toContain("Organization");
    expect(tabs).not.toContain("Permissions");
    expect(
      sections.flatMap((section) => section.items).find((item) => item.tab === "Missions")?.label,
    ).toBe("Tasks");
  });

  it("orders navigation from agents to scheduling to workflows, then administration", () => {
    const section = (label: string) =>
      navSections.find((item) => item.label === label)?.items.map((item) => item.tab) ?? [];

    expect(navSections.map((item) => item.label)).toEqual([
      "Agents",
      "Scheduling",
      "Workflows & pipelines",
      "Review",
      "Platform",
      "Integrations",
      "Operate",
      "Organization",
      "Administration",
    ]);
    expect(section("Agents")).toEqual(["Missions"]);
    expect(section("Scheduling")).toEqual(["Schedules"]);
    expect(section("Workflows & pipelines")).toEqual([
      "Workflows",
      "Pipelines",
      "Runs",
      "PipelineRuns",
      "Orchestrations",
    ]);
    expect(section("Review")).toEqual(["Approvals", "Gates", "Notifications"]);
    expect(section("Platform")).toEqual(["Packages", "Workspaces", "Files", "Configs", "Secrets"]);
    expect(section("Integrations")).toEqual([
      "ExecutionProfiles",
      "ExternalItems",
      "Events",
      "IngressControl",
    ]);
    expect(section("Operate")).toEqual(["Console", "Replicas", "Dev"]);
    const allTabs = navSections.flatMap((item) => item.items.map((entry) => entry.tab));
    expect(allTabs.filter((tab) => tab === "Packages")).toHaveLength(1);
    expect(allTabs).not.toContain("Providers");
    expect(allTabs).not.toContain("Functions");
    expect(navSectionForTab("Schedules")).toBe("Scheduling");
    expect(navSectionForTab("Notifications")).toBe("Review");
    expect(navSectionForTab("Profile")).toBe("Account");
  });

  it("uses distinct icons for workspaces and orchestrations", () => {
    const items = navSections.flatMap((section) => section.items);

    expect(items.find((item) => item.tab === "Workspaces")?.icon).toBe("workspace");
    expect(items.find((item) => item.tab === "Orchestrations")?.icon).toBe("orchestration");
  });
});
