import app from "../../../App.vue?raw";
import { describe, expect, it } from "vitest";
import { tabs } from "../nav-config";
import { DEFAULT_TAB_OPTIONS } from "../../services/display-preferences";
const views = import.meta.glob("../../../ui/views/*View.vue");

describe("one callable catalog surface", () => {
  it("ships Packages without either retired view or shell mount", () => {
    expect(tabs).toContain("Packages");
    expect(DEFAULT_TAB_OPTIONS.some((option) => option.value === "Packages")).toBe(true);

    for (const retired of ["Providers", "Functions"]) {
      expect(tabs).not.toContain(retired);
      expect(app).not.toContain(`${retired}View`);
      expect(views).not.toHaveProperty(`../../../ui/views/${retired}View.vue`);
    }
  });
});
