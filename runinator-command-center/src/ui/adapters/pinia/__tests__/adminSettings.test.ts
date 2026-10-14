import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { navSections } from "../app";
import { useAdminSettingsStore } from "../adminSettings";
import { useAppStore } from "../app";

vi.mock("../../../../core/api/commandCenterApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../../core/api/commandCenterApi")>()),
  fetchCredentials: vi.fn(),
  fetchForeignLanguageRuntime: vi.fn(),
  saveForeignLanguageRuntime: vi.fn(),
  fetchServerSettings: vi.fn(),
  saveServerSettings: vi.fn(),
}));

import {
  fetchCredentials,
  fetchForeignLanguageRuntime,
  fetchServerSettings,
  saveForeignLanguageRuntime,
  saveServerSettings,
} from "../../../../core/api/commandCenterApi";

describe("admin settings store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    vi.stubGlobal("window", {
      clearTimeout: vi.fn(),
      setTimeout: vi.fn(),
    });
    useAdminSettingsStore().clear();
    vi.mocked(fetchCredentials).mockResolvedValue([]);
    vi.mocked(fetchForeignLanguageRuntime).mockResolvedValue({
      scope: "foreign_languages",
      name: "python",
      kind: "config",
      value: {
        image: "python:3.13",
        prepare: [["/opt/python", "-m", "pip", "install", "requests"]],
        environment: { PYTHONUNBUFFERED: "1" },
        toolchain: {
          executable: "/opt/python",
          build_args: ["-X", "dev"],
          run_args: ["--verbose"],
        },
        limits: {
          memory_mb: 4096,
          cpu_millis: 3000,
          pids: 300,
          tmpfs_mb: 768,
          max_output_bytes: 2097152,
        },
      },
    });
    vi.mocked(saveForeignLanguageRuntime).mockResolvedValue({
      success: true,
      message: "saved",
    });
    vi.mocked(fetchServerSettings).mockResolvedValue({
      values: { authentication: { max_refreshes: 100 } },
      catalog: [
        {
          key: "authentication.max_refreshes",
          section: "Authentication",
          label: "Maximum refreshes",
          description: "Maximum rotations allowed for one login session.",
          unit: "refreshes",
          default: 100,
          minimum: 1,
          maximum: 100000,
          usual_minimum: 10,
          usual_maximum: 1000,
        },
      ],
    });
    vi.mocked(saveServerSettings).mockImplementation(async (values) => ({
      values,
      catalog: await fetchServerSettings().then((response) => response.catalog),
    }));
  });

  it("shows settings under the administration left nav section", () => {
    const admin = navSections.find((section) => section.label === "Administration");

    expect(admin?.items).toContainEqual({
      tab: "AdminSettings",
      label: "Settings",
      icon: "settings",
      description: "Change server settings carefully and validate language/runtime paths first.",
      requires: "credentials:manage",
    });
  });

  it("loads all default foreign language runtimes when no overrides exist", async () => {
    const settings = useAdminSettingsStore();

    await settings.refresh();

    expect(settings.languages.map((runtime) => [runtime.language, runtime.image])).toEqual([
      ["python", "python:3.14.7"],
      ["javascript", "node:22"],
      ["bash", "bash:5.2"],
      ["commonlisp", "clfoundation/sbcl:2.6.1-bookworm"],
      ["cobol", "debian:bookworm-slim"],
      ["c", "debian:bookworm-slim"],
      ["cpp", "debian:bookworm-slim"],
      ["fortran", "debian:bookworm-slim"],
      ["ada", "debian:bookworm-slim"],
      ["haskell", "debian:bookworm-slim"],
      ["ocaml", "debian:bookworm-slim"],
      ["erlang", "debian:bookworm-slim"],
      ["rust", "rust:1.98.1-slim"],
      ["ruby", "ruby:3.3"],
      ["perl", "perl:5.40"],
      ["php", "php:8.3-cli"],
      ["go", "golang:1.26"],
      ["swift", "swift:6.3"],
      ["powershell", "mcr.microsoft.com/dotnet/sdk:8.0"],
      ["csharp", "mcr.microsoft.com/dotnet/sdk:10.0"],
      ["fsharp", "mcr.microsoft.com/dotnet/sdk:10.0"],
      ["vbnet", "mcr.microsoft.com/dotnet/sdk:10.0"],
    ]);
    expect(
      settings.languages
        .find((runtime) => runtime.language === "commonlisp")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("cl-yason");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "cobol")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("gnucobol");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "c")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("gcc");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "cpp")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("g++");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "fortran")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("gfortran");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "ada")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("gnat");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "haskell")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("libghc-aeson-dev");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "ocaml")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("libyojson-ocaml-dev");
    expect(
      settings.languages
        .find((runtime) => runtime.language === "erlang")
        ?.prepare.flat()
        .join("\n"),
    ).toContain("erlang-jiffy");
    expect(fetchForeignLanguageRuntime).not.toHaveBeenCalled();
  });

  it("loads and saves per-language foreign runtime overrides", async () => {
    vi.mocked(fetchCredentials).mockResolvedValue([
      {
        scope: "foreign_languages",
        name: "python",
        kind: "config",
      },
    ]);
    const settings = useAdminSettingsStore();

    await settings.refresh();
    const python = settings.languages.find((runtime) => runtime.language === "python");
    expect(python?.image).toBe("python:3.13");
    expect(python?.prepare).toEqual([["/opt/python", "-m", "pip", "install", "requests"]]);
    expect(python?.environment_text).toBe("PYTHONUNBUFFERED=1");
    expect(python?.executable).toBe("/opt/python");
    expect(python?.build_args_text).toBe("-X\ndev");
    expect(python?.memory_mb).toBe(4096);

    if (!python) {
      throw new Error("missing python runtime");
    }

    python.image = "python:3.13-slim";
    await settings.saveLanguage("python");

    expect(saveForeignLanguageRuntime).toHaveBeenCalledWith("python", {
      execution: "container",
      image: "python:3.13-slim",
      prepare: [["/opt/python", "-m", "pip", "install", "requests"]],
      environment: { PYTHONUNBUFFERED: "1" },
      toolchain: {
        executable: "/opt/python",
        build_args: ["-X", "dev"],
        run_args: ["--verbose"],
      },
      limits: {
        memory_mb: 4096,
        cpu_millis: 3000,
        pids: 300,
        tmpfs_mb: 768,
        max_output_bytes: 2097152,
      },
    });
  });

  it("preserves multiline argument boundaries and snapshots preparation edits", async () => {
    const settings = useAdminSettingsStore();
    const prepare = [["sh", "-eu", "-c", "printf 'first\\nsecond'\nexit 0"]];
    const expected = prepare.map((command) => [...command]);
    settings.updateLanguagePreparation("python", prepare);
    prepare[0][3] = "changed outside the store";

    await settings.saveLanguage("python");
    expect(saveForeignLanguageRuntime).toHaveBeenCalledWith(
      "python",
      expect.objectContaining({ prepare: expected }),
    );
  });

  it("rejects malformed preparation before saving", async () => {
    const settings = useAdminSettingsStore();
    settings.updateLanguagePreparation("python", [[""]]);

    await settings.saveLanguage("python");
    expect(saveForeignLanguageRuntime).not.toHaveBeenCalled();
    expect(useAppStore().errorText).toContain("preparation commands need an executable");
  });

  it("requires explicit migration of deprecated runtime scripts", async () => {
    vi.mocked(fetchCredentials).mockResolvedValue([
      { scope: "foreign_languages", name: "python", kind: "config" },
    ]);
    vi.mocked(fetchForeignLanguageRuntime).mockResolvedValue({
      scope: "foreign_languages",
      name: "python",
      kind: "config",
      value: { image: "python:3.14.7", prepare: [], setup_script: "old script" },
    });
    const settings = useAdminSettingsStore();

    await settings.refresh();
    expect(useAppStore().errorText).toContain("explicit upgrade from setup_script to prepare");
    expect(settings.loaded).toBe(false);
    expect(saveForeignLanguageRuntime).not.toHaveBeenCalled();
  });

  it("loads, validates, and saves catalog-driven server settings", async () => {
    const settings = useAdminSettingsStore();

    await settings.refreshServerSettings();
    settings.updateServerSetting("authentication.max_refreshes", 250);
    await settings.saveServerSettings();

    expect(settings.serverCatalog).toHaveLength(1);
    expect(settings.serverValues.authentication.max_refreshes).toBe(250);
    expect(saveServerSettings).toHaveBeenCalledWith({
      authentication: { max_refreshes: 250 },
    });
  });

  it("edits worker concurrency through the server settings catalog", async () => {
    vi.mocked(fetchServerSettings).mockResolvedValue({
      values: {
        authentication: { max_refreshes: 100 },
        workers: { max_concurrent_actions: 4 },
      },
      catalog: [
        {
          key: "workers.max_concurrent_actions",
          section: "Workers",
          label: "Maximum concurrent actions",
          description: "Maximum provider actions each standalone worker executes at once.",
          unit: "actions",
          default: 4,
          minimum: 1,
          maximum: 1024,
          usual_minimum: 1,
          usual_maximum: 32,
        },
      ],
    });
    const settings = useAdminSettingsStore();

    await settings.refreshServerSettings();
    settings.updateServerSetting("workers.max_concurrent_actions", 12);
    await settings.saveServerSettings();

    expect(settings.serverValues.workers.max_concurrent_actions).toBe(12);
    expect(saveServerSettings).toHaveBeenCalledWith({
      authentication: { max_refreshes: 100 },
      workers: { max_concurrent_actions: 12 },
    });
  });

  it("edits waker and engine worker concurrency through the server settings catalog", async () => {
    vi.mocked(fetchServerSettings).mockResolvedValue({
      values: {
        authentication: { max_refreshes: 100 },
        wakers: { max_concurrent_wakes: 32, max_wake_sleep_seconds: 20 },
        background_engine: { max_concurrent_ingress: 16 },
      },
      catalog: [
        {
          key: "wakers.max_concurrent_wakes",
          section: "Wakers",
          label: "Maximum concurrent wakes",
          description: "Maximum wake messages each waker services at once.",
          unit: "wakes",
          default: 32,
          minimum: 1,
          maximum: 4096,
          usual_minimum: 8,
          usual_maximum: 128,
        },
        {
          key: "background_engine.max_concurrent_ingress",
          section: "Engine Workers",
          label: "Maximum concurrent ingress",
          description: "Maximum ingress messages each engine worker applies at once.",
          unit: "messages",
          default: 16,
          minimum: 1,
          maximum: 1024,
          usual_minimum: 4,
          usual_maximum: 64,
        },
      ],
    });
    const settings = useAdminSettingsStore();

    await settings.refreshServerSettings();
    settings.updateServerSetting("wakers.max_concurrent_wakes", 48);
    settings.updateServerSetting("background_engine.max_concurrent_ingress", 24);
    await settings.saveServerSettings();

    expect(settings.serverValues.wakers.max_concurrent_wakes).toBe(48);
    expect(settings.serverValues.background_engine.max_concurrent_ingress).toBe(24);
    expect(saveServerSettings).toHaveBeenCalledWith({
      authentication: { max_refreshes: 100 },
      wakers: { max_concurrent_wakes: 48, max_wake_sleep_seconds: 20 },
      background_engine: { max_concurrent_ingress: 24 },
    });
  });

  it("updates boolean archiver settings without coercing them to numbers", async () => {
    vi.mocked(fetchServerSettings).mockResolvedValue({
      values: {
        authentication: { max_refreshes: 100 },
        archiver: { dry_run: false },
      },
      catalog: [
        {
          key: "archiver.dry_run",
          section: "Archiver",
          label: "Dry run",
          description: "Discover eligible rows without deleting them.",
          unit: "",
          kind: "boolean",
          default: 0,
          minimum: 0,
          maximum: 1,
          usual_minimum: 0,
          usual_maximum: 1,
        },
      ],
    });
    const settings = useAdminSettingsStore();

    await settings.refreshServerSettings();
    settings.updateServerSetting("archiver.dry_run", true);
    await settings.saveServerSettings();

    expect(settings.serverValues.archiver.dry_run).toBe(true);
    expect(saveServerSettings).toHaveBeenCalledWith({
      authentication: { max_refreshes: 100 },
      archiver: { dry_run: true },
    });
  });
});
