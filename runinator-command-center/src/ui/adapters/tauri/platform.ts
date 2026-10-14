import { browserDialogs } from "../browser/dialogs";
import { localStorageAuth } from "../browser/auth-storage";
import { getServiceStatus, startServiceDiscovery } from "../../../core/api/commandCenterApi";
import type { PlatformAdapter } from "../../../core/platform/types";
import { tauriCommandRuntime } from "./command-runtime";
import { isTauriRuntime, listenTauri } from "./runtime";
import { pickFileFromBrowser, downloadBlob, downloadTextFile } from "../browser/files";

export function createTauriPlatformAdapter(): PlatformAdapter {
  const desktop = isTauriRuntime();

  return {
    runtime: tauriCommandRuntime,
    authStorage: localStorageAuth,
    dialogs: browserDialogs,
    serviceDiscovery: {
      isDesktop: () => desktop,
      webServiceUrl: () => tauriCommandRuntime.wsBaseUrl(),
      getInitialStatus: () => getServiceStatus(),
      startDiscovery: () => startServiceDiscovery().then(() => undefined),
      listenServiceUrlChanged: async (handler) =>
        listenTauri("service-url-changed", (event) => {
          const payload = event.payload as { service_url?: string | null } | null;
          const url = payload?.service_url ?? null;
          tauriCommandRuntime.setServiceUrl(url);
          handler(url);
        }),
      listenDiscoveryError: async (handler) =>
        listenTauri("service-discovery-error", (event) => {
          handler(String(event.payload));
        }),
    },
    filePicker: { pickFile: pickFileFromBrowser },
    downloads: { downloadBlob, downloadTextFile },
  };
}
