import { browserDialogs } from "./dialogs";
import { localStorageAuth } from "./auth-storage";
import { wsBaseUrl } from "../../../core/api/httpRuntime";
import type { PlatformAdapter, ServiceDiscovery } from "../../../core/platform/types";
import { browserCommandRuntime } from "./runtime";
import { pickFileFromBrowser, downloadBlob, downloadTextFile } from "./files";

const browserServiceDiscovery: ServiceDiscovery = {
  isDesktop: () => false,
  webServiceUrl: () => wsBaseUrl(),
  getInitialStatus: () => Promise.resolve({ service_url: wsBaseUrl() || null }),
  startDiscovery: () => Promise.resolve(),
  listenServiceUrlChanged: () => Promise.resolve(() => undefined),
  listenDiscoveryError: () => Promise.resolve(() => undefined),
};

export function createBrowserPlatformAdapter(): PlatformAdapter {
  return {
    runtime: browserCommandRuntime,
    authStorage: localStorageAuth,
    dialogs: browserDialogs,
    serviceDiscovery: browserServiceDiscovery,
    filePicker: { pickFile: pickFileFromBrowser },
    downloads: { downloadBlob, downloadTextFile },
  };
}
