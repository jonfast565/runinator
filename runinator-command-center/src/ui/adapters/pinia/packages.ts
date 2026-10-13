import { defineStore } from "pinia";
import { computed } from "vue";
import { packagesService, appService } from "../../../core/services";
import type { CodePackage } from "../../../core/domain/models";
import type { PackagePublish } from "../../../core/services/packages";
import { mirrorServiceState } from "./sync";

export const usePackagesStore = defineStore("packages", () => {
  const state = mirrorServiceState(packagesService);

  const filteredPackages = computed(() =>
    packagesService.filteredPackages(appService.normalizedSearch),
  );

  return {
    packages: computed(() => state.value.packages),
    preparations: computed(() => state.value.preparations),
    preparationError: computed(() => state.value.preparationError),
    detailError: computed(() => state.value.detailError),
    refreshError: computed(() => state.value.refreshError),
    refreshPreparations: () => packagesService.refreshPreparations(),
    catalog: computed(() => state.value.catalog),
    selectedPackage: computed(() => state.value.selectedPackage),
    filteredPackages,
    // the exports of the selected package across every version, which is what a reader tracing a
    // pinned workflow needs — the package's own `exports` only carries the default alias's.
    selectedExports: computed(() => {
      const id = state.value.selectedPackage?.id;
      return id ? packagesService.exportsForPackage(id) : [];
    }),
    refreshPackages: () => packagesService.refreshPackages(),
    selectPackage: (pkg: CodePackage | null) => packagesService.selectPackage(pkg),
    clearPackages: () => {
      packagesService.clearPackages();
    },
    promote: (alias: string, version: number) => packagesService.promote(alias, version),
    publish: (request: PackagePublish) => packagesService.publish(request),
    restore: (packageName: string) => packagesService.restore(packageName),
    removeAlias: (alias: string) =>
      packagesService.removeAlias(alias, {
        confirm: (message) => window.confirm(message),
        prompt: (message) => window.prompt(message),
      }),
    removeSelected: () =>
      packagesService.removeSelected({
        confirm: (message) => window.confirm(message),
        prompt: (message) => window.prompt(message),
      }),
  };
});
