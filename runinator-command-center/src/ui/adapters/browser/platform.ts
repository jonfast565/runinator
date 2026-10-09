import { localStorageAuth } from "./auth-storage";
import { wsBaseUrl } from "../../../core/api/httpRuntime";
import type {
  PlatformAdapter,
  PlatformDialogs,
  ServiceDiscovery,
} from "../../../core/platform/types";
import { browserCommandRuntime } from "./runtime";
import { pickFileFromBrowser, downloadBlob, downloadTextFile } from "./files";

const browserDialogs: PlatformDialogs = {
  confirm(message) {
    return typeof confirm === "function" ? confirm(message) : true;
  },
  prompt(message) {
    return typeof prompt === "function" ? prompt(message) : null;
  },
};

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
