import { invoke } from "@tauri-apps/api/core";
import { defaultHttpRuntime, type HttpRuntime } from "../../../core/api/httpRuntime";
import type { ServiceStatusSnapshot } from "../../../core/platform/types";
import { isTauriRuntime as detectTauri } from "./runtime";
import type { CommandRuntime } from "../../../core/api/runtime";

export { isTauriRuntime, listenTauri } from "./runtime";

// Only operations that need the local machine cross IPC. Service operations always use HTTP.
const NATIVE_COMMANDS = new Set([
  "start_service_discovery",
  "choose_personal_source",
  "personal_agent_readiness",
  "retry_personal_runtime",
  "inspect_dev_pack",
  "read_dev_pack_file",
  "write_dev_pack_file",
  "prepare_dev_pack",
  "analyze_dev_pack",
]);

export function createTauriCommandRuntime(
  nativeInvoke: CommandRuntime["invoke"] = invoke,
  http: HttpRuntime = defaultHttpRuntime,
  isDesktop: () => boolean = detectTauri,
) {
  let initialized = false;
  let revision = 0;
  let pendingStatus: Promise<ServiceStatusSnapshot> | null = null;

  if (isDesktop()) {
    http.setServiceUrl(null);
  }

  function setServiceUrl(url: string | null) {
    initialized = true;
    revision++;
    http.setServiceUrl(url);
  }

  function getServiceStatus(): Promise<ServiceStatusSnapshot> {
    if (pendingStatus) {
      return pendingStatus;
    }

    const started = revision;
    const request = nativeInvoke<ServiceStatusSnapshot>("get_service_status").then((status) => {
      if (revision === started) {
        setServiceUrl(status.service_url);
      }

      return { service_url: http.wsBaseUrl() || null };
    });
    pendingStatus = request;
    void request
      .finally(() => {
        pendingStatus = null;
      })
      .catch(() => undefined);
    return request;
  }

  const runtime: CommandRuntime = {
    isTauri: isDesktop,
    async invoke<T>(name: string, args?: Record<string, unknown>): Promise<T> {
      if (!isDesktop()) {
        return http.invokeViaHttp<T>(name, args);
      }

      if (name === "get_service_status") {
        return (await getServiceStatus()) as T;
      }

      if (NATIVE_COMMANDS.has(name)) {
        return nativeInvoke<T>(name, args);
      }

      if (!initialized) {
        await getServiceStatus();
      }

      return http.invokeViaHttp<T>(name, args);
    },
    wsBaseUrl: http.wsBaseUrl,
    apiBaseUrl: http.apiBaseUrl,
  };
  return { ...runtime, setServiceUrl };
}

export const tauriCommandRuntime = createTauriCommandRuntime();
