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

  it("presents personal mode as a mission-first harness without collaborative controls", () => {
    const sections = visibleNavSections({
      can: () => true,
      isDesktop: true,
      isPlatformScope: true,
      profile: "personal",
      capabilities: [],
    });
    const tabs = labels(sections);

    expect(sections[0]?.label).toBe("Agent work");
    expect(sections[0]?.items.map((item) => item.tab)).toEqual([
      "Runs",
      "Missions",
      "Approvals",
      "Notifications",
      "Schedules",
    ]);
    expect(tabs).not.toContain("ExecutionProfiles");
    expect(tabs).not.toContain("Replicas");
    expect(tabs).not.toContain("Organization");
    expect(tabs).not.toContain("Permissions");
    expect(
      sections.flatMap((section) => section.items).find((item) => item.tab === "Missions")?.label,
    ).toBe("Tasks");
  });

  it("groups navigation by the operator's workflow", () => {
    const section = (label: string) =>
      navSections.find((item) => item.label === label)?.items ?? [];

    expect(section("Build").map((item) => item.tab)).toEqual([
      "Workflows",
      "Pipelines",
      "Packages",
      "Workspaces",
      "Files",
    ]);
    expect(section("Run & review").map((item) => item.tab)).toEqual([
      "Runs",
      "PipelineRuns",
      "Orchestrations",
      "Missions",
      "Approvals",
      "Gates",
    ]);
    const allTabs = navSections.flatMap((section) => section.items.map((item) => item.tab));
    expect(allTabs.filter((tab) => tab === "Packages")).toHaveLength(1);
    expect(allTabs).not.toContain("Providers");
    expect(allTabs).not.toContain("Functions");
    expect(section("Operate").map((item) => item.tab)).toEqual([
      "Console",
      "Replicas",
      "Schedules",
      "Configs",
      "Secrets",
      "Dev",
    ]);
    expect(navSectionForTab("Packages")).toBe("Build");
    expect(navSectionForTab("Notifications")).toBe("Integrations");
    expect(navSectionForTab("Profile")).toBe("Account");
  });

  it("uses distinct icons for workspaces and orchestrations", () => {
    const items = navSections.flatMap((section) => section.items);

    expect(items.find((item) => item.tab === "Workspaces")?.icon).toBe("workspace");
    expect(items.find((item) => item.tab === "Orchestrations")?.icon).toBe("orchestration");
  });
});
