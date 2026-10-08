<template>
  <transition name="outage">
    <div
      v-if="app.showOutageBanner || startupError"
      class="flex items-center gap-2.5 border-b border-danger-fg/50 bg-danger-bg px-3.5 py-2 text-[13px] font-medium text-danger-fg"
      role="alert"
    >
      <span
        class="inline-flex size-7 shrink-0 items-center justify-center rounded-md bg-danger/15 text-danger-fg"
      >
        <Icon name="alert" :size="15" />
      </span>
      <span class="min-w-0 flex-1">{{
        startupError || "Runinator service is unreachable right now. Retrying automatically."
      }}</span>
      <button
        v-if="desktop && (startupError || auth.operatingProfile === 'personal')"
        type="button"
        class="btn"
        :disabled="retrying"
        @click="retryRuntime"
      >
        {{ retrying ? "Starting…" : "Retry startup" }}
      </button>
      <button
        class="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm border-0 bg-transparent p-0 text-inherit opacity-70 hover:opacity-100"
        aria-label="Dismiss"
        @click="app.dismissOutageBanner()"
      >
        <Icon name="close" :size="13" />
      </button>
    </div>
  </transition>
</template>

<script setup lang="ts">
import { errorMessage } from "../../../core/utils/format";
import { onMounted, onBeforeUnmount, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import Icon from "../shared/Icon.vue";
import { useAppStore } from "../../../ui/adapters/pinia/app";
import { useAuthStore } from "../../../ui/adapters/pinia/auth";
import { isTauriRuntime, listenTauri } from "../../adapters/tauri/runtime";

const app = useAppStore();
const auth = useAuthStore();
const desktop = isTauriRuntime();
const startupError = ref("");
const retrying = ref(false);
let unlisten: (() => void) | undefined;

onMounted(async () => {
  if (desktop) {
    unlisten = await listenTauri("personal-startup-error", (event) => {
      startupError.value = String(event.payload);
    });
  }
});
onBeforeUnmount(() => unlisten?.());
watch(
  () => app.serviceConnected,
  (connected) => {
    if (connected) {
      startupError.value = "";
    }
  },
);

async function retryRuntime() {
  retrying.value = true;
  startupError.value = "";

  try {
    await invoke<string>("retry_personal_runtime");
  } catch (cause) {
    startupError.value = errorMessage(cause);
  } finally {
    retrying.value = false;
  }
}
</script>
