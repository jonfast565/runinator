import { normalizeNetworkError } from "../utils/network-error";

export interface CommandRuntime {
  isTauri(): boolean;
  invoke<T>(name: string, args?: Record<string, unknown>): Promise<T>;
  wsBaseUrl(): string;
  apiBaseUrl(): string;
}

let activeRuntime: CommandRuntime | null = null;

export function setCommandRuntime(runtime: CommandRuntime) {
  activeRuntime = runtime;
}

export function getCommandRuntimeOptional(): CommandRuntime | null {
  return activeRuntime;
}

export function getCommandRuntime(): CommandRuntime {
  if (!activeRuntime) {
    throw new Error(
      "Command runtime has not been configured. Call setCommandRuntime() at bootstrap.",
    );
  }

  return activeRuntime;
}

export function isTauriRuntime() {
  return getCommandRuntimeOptional()?.isTauri() ?? false;
}

const MAX_TRANSPORT_DEPTH = 100;
const MAX_TRANSPORT_STRING_LENGTH = 16 * 1024 * 1024;

/** Reject values JSON/Tauri transports cannot represent faithfully before any request is sent. */
export function assertTransportSafe(
  value: unknown,
  path = "value",
  ancestors = new WeakSet(),
  depth = 0,
): void {
  if (depth > MAX_TRANSPORT_DEPTH) {
    throw new Error(`${path} is nested more than ${String(MAX_TRANSPORT_DEPTH)} levels deep`);
  }

  if (value === null || value === undefined || typeof value === "boolean") {
    return;
  }

  if (typeof value === "number") {
    if (!Number.isFinite(value)) {
      throw new Error(`${path} must be a finite number`);
    }

    return;
  }

  if (typeof value === "string") {
    if (value.length > MAX_TRANSPORT_STRING_LENGTH) {
      throw new Error(`${path} exceeds the ${String(MAX_TRANSPORT_STRING_LENGTH)} character limit`);
    }

    return;
  }

  if (typeof value !== "object") {
    throw new Error(`${path} contains an unsupported ${typeof value} value`);
  }

  if (
    value instanceof ArrayBuffer ||
    ArrayBuffer.isView(value) ||
    (typeof Blob !== "undefined" && value instanceof Blob) ||
    value instanceof Date
  ) {
    if (value instanceof Date && Number.isNaN(value.getTime())) {
      throw new Error(`${path} must be a valid date`);
    }

    return;
  }

  if (ancestors.has(value)) {
    throw new Error(`${path} contains a circular reference`);
  }

  ancestors.add(value);

  if (Array.isArray(value)) {
    value.forEach((entry, index) => {
      assertTransportSafe(entry, `${path}[${String(index)}]`, ancestors, depth + 1);
    });
  } else {
    for (const [key, entry] of Object.entries(value)) {
      assertTransportSafe(entry, `${path}.${key}`, ancestors, depth + 1);
    }
  }

  ancestors.delete(value);
}

export function createCommandSession(resolveRuntime: () => CommandRuntime) {
  let unauthorizedHandler: (() => Promise<boolean>) | null = null;

  async function invoke<T>(name: string, args?: Record<string, unknown>): Promise<T> {
    try {
      return await resolveRuntime().invoke<T>(name, args);
    } catch (error) {
      throw normalizeNetworkError(error);
    }
  }

  async function command<T>(name: string, args?: Record<string, unknown>) {
    assertTransportSafe(args, "args", new WeakSet(), 0);
    return request(
      () => invoke<T>(name, args),
      name !== "login" && name !== "refresh_session" && name !== "logout",
    );
  }

  const request = async <T>(
    operation: () => Promise<T>,
    recoverAuthentication = true,
  ): Promise<T> => {
    try {
      return await operation();
    } catch (error) {
      if (
        unauthorizedHandler &&
        recoverAuthentication &&
        /(?:401|unauthorized|unauthenticated)/i.test(String(error))
      ) {
        const recovered = await unauthorizedHandler();

        if (recovered) {
          return operation().catch((error: unknown) => {
            throw normalizeNetworkError(error);
          });
        }
      }

      throw normalizeNetworkError(error);
    }
  };

  return {
    command,
    request,
    isTauriRuntime: () => resolveRuntime().isTauri(),
    setUnauthorizedHandler(handler: (() => Promise<boolean>) | null) {
      unauthorizedHandler = handler;
    },
  };
}

export type CommandSession = ReturnType<typeof createCommandSession>;
export const defaultCommandSession = createCommandSession(getCommandRuntime);
export const command = defaultCommandSession.command;
export const setUnauthorizedHandler = defaultCommandSession.setUnauthorizedHandler;
