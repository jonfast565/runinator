<template>
  <div
    v-if="message"
    class="flex items-center gap-2.5 border-b border-warning/50 bg-warning-bg px-3.5 py-2 text-[13px] font-medium text-warning-fg"
    role="status"
  >
    <Icon name="alert" :size="15" />
    <span class="min-w-0 flex-1">{{ message }}</span>
    <button class="btn" type="button" @click="app.activeTab = 'AdminSettings'">
      Review license
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useAppStore } from "../../adapters/pinia/app";
import { useAuthStore } from "../../adapters/pinia/auth";
import Icon from "../shared/Icon.vue";

const app = useAppStore();
const auth = useAuthStore();

const message = computed(() => {
  const profile = auth.systemProfile;

  if (!profile || profile.profile === "personal" || profile.license_state === "valid") {
    return "";
  }

  if (profile.license_state === "grace") {
    const deadline = profile.license_grace_ends_at
      ? new Date(profile.license_grace_ends_at).toLocaleDateString()
      : "soon";
    return `Your license is in its grace period through ${deadline}. Existing work continues, but the license should be renewed.`;
  }

  if (profile.license_state === "restricted") {
    return "This installation is in restricted mode. Existing results remain available, but new shared work and administrative changes are paused.";
  }

  if (profile.license_state === "missing") {
    return "This shared installation needs a license before it can accept new work.";
  }

  return "The installed license could not be verified. Existing results remain available while licensing is corrected.";
});
</script>
