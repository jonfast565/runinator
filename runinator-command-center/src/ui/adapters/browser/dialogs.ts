import type { PlatformDialogs } from "../../../core/platform/types";

export const browserDialogs: PlatformDialogs = {
  confirm(message) {
    return typeof confirm === "function" ? confirm(message) : true;
  },
  prompt(message) {
    return typeof prompt === "function" ? prompt(message) : null;
  },
};
