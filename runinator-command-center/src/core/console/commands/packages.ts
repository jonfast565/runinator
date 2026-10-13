import { defaultApi, type ConsolePackagesApi } from "../../api/ports/console-packages";
// `:packages …` and `:invoke …` — published code packages.

import type { JsonRecord } from "../../domain/json";
import { cell, done, json, table, text, time, truncate } from "../format";
import { flag, numberFlag, parseJson, requiredArg } from "../options";
import type { ConsoleCommand } from "../types";
import { UnavailableCommandError } from "../types";

export function createPackageCommands(api: ConsolePackagesApi = defaultApi) {
  const packageCommands: ConsoleCommand[] = [
    {
      path: ["packages", "list"],
      usage: "packages list",
      summary: "list published packages",
      run: async ({ json: raw, print }) => {
        const packages = await api.fetchPackages();

        if (raw) {
          print(json(packages));
          return;
        }

        print(
          table(
            ["name", "namespace", "latest", "updated"],
            packages.map((entry) => [
              truncate(entry.name, 32),
              cell(entry.namespace),
              cell(entry.latest_version),
              time(entry.updated_at),
            ]),
          ),
        );
      },
    },
    {
      path: ["packages", "show"],
      usage: "packages show <package>",
      summary: "show one package with its versions, aliases, and exports",
      run: async ({ args, json: raw, print }) => {
        const detail = await api.fetchPackage(requiredArg(args, 0, "package"));

        if (raw) {
          print(json(detail));
          return;
        }

        print(text(`${detail.name} (latest version ${cell(detail.latest_version)})`));
        print(
          table(
            ["alias", "version"],
            (detail.aliases ?? []).map((alias) => [alias.name, String(alias.version)]),
          ),
        );
        print(
          table(
            ["export", "handler", "description"],
            (detail.exports ?? []).map((entry) => [
              truncate(entry.name, 28),
              truncate(entry.handler, 32),
              truncate(entry.description, 48),
            ]),
          ),
        );
      },
    },
    {
      path: ["packages", "versions"],
      usage: "packages versions <package>",
      summary: "list a package's versions",
      run: async ({ args, json: raw, print }) => {
        const detail = await api.fetchPackage(requiredArg(args, 0, "package"));
        const versions = detail.versions ?? [];

        if (raw) {
          print(json(versions));
          return;
        }

        print(
          table(
            ["version", "digest", "runtime", "published"],
            versions.map((version) => [
              String(version.version),
              truncate(version.artifact_digest, 24),
              cell(version.runtime.runtime),
              time(version.created_at),
            ]),
          ),
        );
      },
    },
    {
      path: ["packages", "catalog"],
      usage: "packages catalog",
      summary: "list every published export as a catalog entry",
      run: async ({ json: raw, print }) => {
        const catalog = await api.fetchPackageCatalog();

        if (raw) {
          print(json(catalog));
          return;
        }

        print(
          table(
            ["package", "export", "version", "aliases"],
            catalog.map((entry) => [
              truncate(entry.package_name, 28),
              truncate(entry.export_name, 28),
              String(entry.version),
              cell(entry.aliases?.join(",")),
            ]),
          ),
        );
      },
    },
    {
      path: ["packages", "alias"],
      usage: "packages alias <package> <alias> [--version N] [--from ALIAS]",
      summary: "point an alias at a version",
      run: async ({ args, flags, print }) => {
        const packageName = requiredArg(args, 0, "package");
        const alias = requiredArg(args, 1, "alias");
        await api.setPackageAlias(
          packageName,
          alias,
          numberFlag(flags, "version"),
          flag(flags, "from"),
        );
        print(done(`moved ${packageName}@${alias}`));
      },
    },
    {
      path: ["packages", "unalias"],
      usage: "packages unalias <package> <alias>",
      summary: "delete an alias; the version it named is untouched",
      run: async ({ args, print }) => {
        const packageName = requiredArg(args, 0, "package");
        const alias = requiredArg(args, 1, "alias");
        await api.deletePackageAlias(packageName, alias);
        print(done(`deleted alias ${packageName}@${alias}`));
      },
    },
    {
      path: ["packages", "delete"],
      usage: "packages delete <package>",
      summary: "archive a package, retaining versions pinned by workflows",
      run: async ({ args, print }) => {
        const packageName = requiredArg(args, 0, "package");
        await api.deletePackage(packageName);
        print(done(`archived ${packageName}`));
      },
    },
    {
      path: ["invoke"],
      usage: "invoke <package.export> [--alias NAME | --version N] [--input JSON]",
      summary: "call a package export and print what it returned",
      run: async ({ args, flags, print }) => {
        const target = requiredArg(args, 0, "package.export");
        const separator = target.lastIndexOf(".");

        if (separator <= 0) {
          throw new Error("the function target must be package.export");
        }

        const input = flag(flags, "input");
        const result = await api.invokePackage(
          target.slice(0, separator),
          target.slice(separator + 1),
          (input === undefined ? {} : parseJson(input, "--input")) as JsonRecord,
          { alias: flag(flags, "alias"), version: numberFlag(flags, "version") },
        );
        print(json(result));
      },
    },
    {
      path: ["packages", "restore"],
      usage: "packages restore <package>",
      summary: "restore an archived package",
      run: async ({ args, print }) => {
        const packageName = requiredArg(args, 0, "package");
        await api.restorePackage(packageName);
        print(done(`restored ${packageName}`));
      },
    },
    ...localOnly([
      ["validate", "packages validate <path>", "check a package directory offline"],
      ["describe", "packages describe <path>", "inspect a local package's contracts"],
      ["prepare", "packages prepare <path>", "install dependencies and compile a local package"],
      ["test", "packages test <path> <export> [--input JSON]", "test a local package export"],
      [
        "publish",
        "packages publish <path> [--alias NAME]",
        "publish one version of a package; the Packages tab's Publish dialog takes a built archive",
      ],
    ]),
  ];

  // publishing archives a working tree, which a browser tab does not have. it stays in the catalog so
  // `:help` says where to run it — either `runinatorctl`, or the Packages tab's Publish dialog, which
  // takes an archive that has already been built.
  function localOnly(entries: [string, string, string][]): ConsoleCommand[] {
    return entries.map(([name, usage, summary]) => ({
      path: ["packages", name],
      usage,
      summary: `${summary} (runinatorctl only)`,
      run: () => {
        throw new UnavailableCommandError(`packages ${name}`, "run it with runinatorctl");
      },
    }));
  }

  return { packageCommands };
}

export const { packageCommands } = createPackageCommands();
