<template>
  <section class="pane h-full overflow-hidden">
    <SplitPane
      class="h-full w-full"
      storage-key="command-center.admin-settings.split"
      :initial-first-pct="24"
      :min-first="200"
      :min-second="380"
      collapsible-first
      first-label="Settings"
      first-icon="settings"
      mobile-mode="toggle"
      :mobile-detail-active="detailActive"
    >
      <!-- section rail: the sections and their per-item subsections. -->
      <template #first>
        <aside class="panel flex min-h-0 flex-col">
          <PanelHeader
            title="Settings"
            icon="settings"
            eyebrow="Configuration catalog"
            description="Choose display, server, or foreign-language runtime settings."
          >
            <button class="btn" :disabled="loading" @click="refreshAll">
              <LoadingSpinner v-if="loading" size="sm" label="Refreshing settings" />
              <Icon v-else name="refresh" />
              <span>Refresh</span>
            </button>
          </PanelHeader>

          <nav
            class="-mx-1 flex min-h-0 flex-1 flex-col gap-2 overflow-auto px-1"
            aria-label="Settings sections"
          >
            <div class="flex flex-col gap-0.5">
              <button
                class="flex w-full cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-2 py-2 text-left font-semibold text-fg hover:bg-surface-muted"
                type="button"
                :class="activeSection === 'operating-profile' ? 'bg-surface-muted text-fg' : ''"
                @click="selectSection('operating-profile')"
              >
                <span>Operating profile</span>
              </button>
            </div>
            <div class="flex flex-col gap-0.5">
              <button
                class="flex w-full cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-2 py-2 text-left font-semibold text-fg hover:bg-surface-muted"
                type="button"
                :class="activeSection === 'display' ? 'bg-surface-muted text-fg' : ''"
                @click="selectSection('display')"
              >
                <span>Display</span>
              </button>
            </div>

            <div class="flex flex-col gap-0.5">
              <button
                class="flex w-full cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-2 py-2 text-left font-semibold text-fg hover:bg-surface-muted"
                type="button"
                :aria-expanded="serverOpen"
                @click="serverOpen = !serverOpen"
              >
                <Icon
                  name="chevron-right"
                  class="transition-transform duration-150 ease-in-out"
                  :class="{ 'rotate-90': serverOpen }"
                />
                <span>Server</span>
                <span
                  class="ml-auto rounded-[10px] border border-border bg-surface-muted px-1.5 py-px text-[0.74rem] text-fg-muted"
                  >{{ settings.serverCatalog.length + settings.runtimeCatalog.length }}</span
                >
              </button>
              <ul v-show="serverOpen" class="m-0 flex list-none flex-col gap-0.5 py-0 pl-[18px]">
                <li v-if="!serverSections.length" class="px-2 py-1.5 text-[0.84rem] text-fg-muted">
                  Nothing loaded yet.
                </li>
                <li v-for="section in serverSections" :key="section">
                  <button
                    class="flex w-full cursor-pointer items-center rounded-r-md border-0 border-l-2 border-transparent bg-transparent px-2 py-1.5 text-left text-fg-muted hover:bg-surface-muted hover:text-fg"
                    type="button"
                    :class="
                      activeSection === 'server' && activeServerSection === section
                        ? 'border-l-accent bg-surface-muted font-semibold text-fg'
                        : ''
                    "
                    @click="selectServerSection(section)"
                  >
                    {{ section }}
                  </button>
                </li>
              </ul>
            </div>

            <div class="flex flex-col gap-0.5">
              <button
                class="flex w-full cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-2 py-2 text-left font-semibold text-fg hover:bg-surface-muted"
                type="button"
                :aria-expanded="languagesOpen"
                @click="languagesOpen = !languagesOpen"
              >
                <Icon
                  name="chevron-right"
                  class="transition-transform duration-150 ease-in-out"
                  :class="{ 'rotate-90': languagesOpen }"
                />
                <span>Foreign Languages</span>
                <span
                  class="ml-auto rounded-[10px] border border-border bg-surface-muted px-1.5 py-px text-[0.74rem] text-fg-muted"
                  >{{ settings.languages.length }}</span
                >
              </button>
              <ul v-show="languagesOpen" class="m-0 flex list-none flex-col gap-0.5 py-0 pl-[18px]">
                <li v-for="runtime in settings.languages" :key="runtime.language">
                  <button
                    class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-r-md border-0 border-l-2 border-transparent bg-transparent px-2 py-1.5 text-left text-fg-muted hover:bg-surface-muted hover:text-fg"
                    type="button"
                    :class="
                      activeSection === 'languages' && selectedLanguage === runtime.language
                        ? 'border-l-accent bg-surface-muted font-semibold text-fg'
                        : ''
                    "
                    @click="selectLanguage(runtime.language)"
                  >
                    <span class="min-w-0 truncate">{{ runtime.label }}</span>
                    <span class="shrink-0 text-[0.76rem] text-fg-muted">{{
                      runtime.language
                    }}</span>
                  </button>
                </li>
              </ul>
            </div>
          </nav>
        </aside>
      </template>

      <template #second>
        <div class="panel details settings-details flex min-h-0 flex-col gap-4">
          <MobileBackBar label="Back to settings" @back="detailActive = false" />

          <!-- display preferences panel -->
          <template v-if="activeSection === 'operating-profile'">
            <header class="flex items-center gap-1">
              <h2 class="m-0 text-base font-semibold text-fg">Sharing and deployment</h2>
              <HelpBubble
                text="Local mode keeps Runinator on this machine. Shared mode adds sign-in, people, remote agents, and network access."
                label="About operating profiles"
              />
            </header>
            <div class="grid max-w-3xl gap-4 rounded-lg border border-border p-4">
              <div>
                <h3 class="m-0 text-sm font-semibold text-fg">{{ profileLabel }}</h3>
                <p class="mt-1 mb-0 text-sm text-fg-muted">{{ profileDescription }}</p>
              </div>
              <div
                v-if="systemProfile?.transition"
                class="rounded-md border border-border bg-surface-muted p-3 text-sm text-fg-muted"
                role="status"
              >
                <strong class="text-fg">{{ transitionLabel }}</strong>
                <span v-if="systemProfile.transition.blocker_count">
                  · waiting for {{ systemProfile.transition.blocker_count }} active run(s)
                </span>
                <p v-if="systemProfile.transition.message" class="mt-1 mb-0">
                  {{ systemProfile.transition.message }}
                </p>
                <button
                  v-if="systemProfile.transition.state === 'draining'"
                  class="btn mt-2"
                  @click="cancelTransition"
                >
                  Keep shared mode
                </button>
              </div>
              <details>
                <summary class="cursor-pointer font-semibold">License and installation</summary>
                <div class="mt-3 grid gap-3">
                  <p class="m-0 text-sm text-fg-muted">
                    License status: <strong class="text-fg">{{ licenseLabel }}</strong>
                  </p>
                  <label class="grid gap-1.5">
                    <span class="font-semibold">This installation</span>
                    <span class="flex gap-2">
                      <input class="min-w-0 flex-1" readonly :value="installationId" />
                      <button class="btn" type="button" @click="copyInstallationId">Copy</button>
                    </span>
                  </label>
                  <label class="grid gap-1.5">
                    <span class="font-semibold">Import a license file</span>
                    <input type="file" accept=".runinator-license,.txt" @change="readLicenseFile" />
                  </label>
                  <details>
                    <summary class="cursor-pointer text-sm">Paste a signed token</summary>
                    <label class="mt-2 grid gap-1.5">
                      <span class="sr-only">Signed license token</span>
                      <textarea
                        v-model="licenseToken"
                        class="min-h-24 font-mono"
                        spellcheck="false"
                      />
                    </label>
                  </details>
                  <button
                    class="btn w-fit"
                    :disabled="profileBusy || !licenseToken.trim()"
                    @click="saveLicense"
                  >
                    Import license
                  </button>
                </div>
              </details>
              <div v-if="preflight" class="rounded-md border border-border p-3 text-sm">
                <strong>Before switching</strong>
                <ul class="mb-0 pl-5 text-fg-muted">
                  <li v-for="effect in preflight.effects" :key="effect">{{ effect }}</li>
                  <li v-for="blocker in preflight.blockers" :key="blocker" class="text-danger-fg">
                    {{ blocker }}
                  </li>
                </ul>
              </div>
              <template v-if="systemProfile?.profile === 'personal'">
                <label v-if="preflight?.users === 0" class="grid gap-1.5"
                  ><span class="font-semibold">First admin username</span
                  ><input v-model="adminUsername" autocomplete="username" required
                /></label>
                <label v-if="preflight?.users === 0" class="grid gap-1.5"
                  ><span class="font-semibold">First admin password</span
                  ><input
                    v-model="adminPassword"
                    type="password"
                    autocomplete="new-password"
                    minlength="12"
                    required
                /></label>
                <button
                  class="btn btn-primary w-fit"
                  :disabled="!canSwitchToTeam"
                  @click="switchToTeam"
                >
                  Enable shared mode
                </button>
              </template>
              <button
                v-else-if="systemProfile?.profile === 'team'"
                class="btn w-fit"
                :disabled="profileBusy || !preflight?.ready"
                @click="switchToPersonal"
              >
                Return to local mode
              </button>
            </div>
          </template>

          <template v-else-if="activeSection === 'display'">
            <header class="flex items-center gap-1">
              <h2 class="m-0 text-base font-semibold text-fg">Display</h2>
              <HelpBubble
                text="These preferences are stored in this browser and apply to you alone."
                label="About display settings"
              />
            </header>

            <div class="flex flex-col rounded-lg border border-border">
              <div
                class="flex items-center justify-between gap-6 border-b border-border-faint px-4 py-3.5 max-md:flex-col max-md:items-start max-md:gap-2.5"
              >
                <div class="flex flex-col gap-0.5">
                  <span class="font-semibold">Theme</span>
                </div>
                <div class="flex flex-wrap gap-1.5">
                  <label
                    v-for="opt in themeOptions"
                    :key="opt.value"
                    class="flex cursor-pointer items-center gap-1.5 rounded-md border border-border-strong bg-surface px-3 py-1.5 whitespace-nowrap select-none hover:border-border-hover hover:bg-surface-hover"
                    :class="
                      prefs.theme === opt.value
                        ? 'border-accent bg-accent-soft font-semibold text-accent-text'
                        : ''
                    "
                  >
                    <input
                      class="hidden"
                      type="radio"
                      name="theme"
                      :value="opt.value"
                      :checked="prefs.theme === opt.value"
                      @change="prefs.setTheme(opt.value)"
                    />
                    {{ opt.label }}
                  </label>
                </div>
              </div>

              <div
                class="flex items-center justify-between gap-6 border-b border-border-faint px-4 py-3.5 max-md:flex-col max-md:items-start max-md:gap-2.5"
              >
                <div class="flex flex-col gap-0.5">
                  <span class="font-semibold">Default page</span>
                </div>
                <select
                  class="w-auto min-w-40"
                  :value="prefs.defaultTab"
                  @change="onDefaultTabChange"
                >
                  <option v-for="opt in tabOptions" :key="opt.value" :value="opt.value">
                    {{ opt.label }}
                  </option>
                </select>
              </div>

              <label
                class="flex cursor-pointer items-center justify-between gap-6 px-4 py-3.5 max-md:items-start"
              >
                <span class="flex flex-col gap-0.5">
                  <span class="font-semibold">System timeline events</span>
                  <span class="text-[0.84rem] text-fg-muted">
                    Show workspace lifecycle activity alongside authored workflow steps.
                  </span>
                </span>
                <input
                  class="mt-0.5 size-4 shrink-0"
                  type="checkbox"
                  :checked="prefs.isTimelineEventCategoryVisible('system')"
                  @change="
                    prefs.setTimelineEventCategoryVisible(
                      'system',
                      ($event.target as HTMLInputElement).checked,
                    )
                  "
                />
              </label>
            </div>
          </template>

          <template v-else-if="activeSection === 'server'">
            <header class="flex items-center gap-1">
              <h2 class="m-0 text-base font-semibold text-fg">
                {{ activeServerSection || "Server" }}
              </h2>
              <HelpBubble
                text="Platform-wide values are validated by the server and picked up by the replicas that own them without a restart."
                label="About server settings"
              />
            </header>

            <EmptyState
              v-if="!activeServerDefinitions.length && !activeRuntimeDefinitions.length"
              icon="settings"
              :loading="loading"
              loading-message="Loading server settings…"
              title="No server settings in this section"
            />
            <form
              v-else
              class="grid max-w-3xl gap-3.5"
              @submit.prevent="settings.saveServerSettings"
            >
              <label
                v-for="definition in activeServerDefinitions"
                :key="definition.key"
                class="grid gap-1.5 rounded-lg border border-border p-4"
              >
                <span class="font-semibold text-fg">{{ definition.label }}</span>
                <span class="text-[0.84rem] text-fg-muted">{{ definition.description }}</span>
                <input
                  v-if="definition.kind === 'boolean'"
                  type="checkbox"
                  :checked="serverValue(definition.key) === true"
                  @change="
                    settings.updateServerSetting(
                      definition.key,
                      ($event.target as HTMLInputElement).checked,
                    )
                  "
                />
                <input
                  v-else
                  type="number"
                  required
                  step="1"
                  :min="definition.minimum"
                  :max="definition.maximum"
                  :value="serverValue(definition.key)"
                  @input="
                    settings.updateServerSetting(
                      definition.key,
                      Number(($event.target as HTMLInputElement).value),
                    )
                  "
                />
                <span v-if="definition.kind !== 'boolean'" class="text-[0.78rem] text-fg-muted">
                  Usual {{ definition.usual_minimum.toLocaleString() }}–{{
                    definition.usual_maximum.toLocaleString()
                  }}
                  {{ definition.unit }}; valid {{ definition.minimum.toLocaleString() }}–{{
                    definition.maximum.toLocaleString()
                  }}; default {{ definition.default.toLocaleString() }}.
                </span>
              </label>
              <article
                v-for="definition in activeRuntimeDefinitions"
                :key="definition.key"
                class="grid gap-1.5 rounded-lg border border-border p-4"
              >
                <span class="font-semibold text-fg">{{ definition.label }}</span>
                <span class="text-[0.84rem] text-fg-muted">{{ definition.description }}</span>
                <code class="rounded bg-surface-muted px-2 py-1.5 text-sm break-all">{{
                  definition.value
                }}</code>
                <span class="text-[0.78rem] text-fg-muted"
                  >Source: {{ definition.source
                  }}<template v-if="definition.restart_required">
                    · restart required to change</template
                  ><template v-if="definition.sensitive"> · sensitive value hidden</template></span
                >
              </article>
              <button
                v-if="activeServerDefinitions.length"
                class="btn btn-primary justify-self-start"
                type="submit"
              >
                <Icon name="save" />
                <span>Save server settings</span>
              </button>
            </form>
          </template>

          <!-- language runtime panel -->
          <template v-else-if="activeSection === 'languages'">
            <header class="flex items-center gap-1">
              <h2 class="m-0 text-base font-semibold text-fg">
                {{ activeLanguage ? activeLanguage.label : "Foreign Languages" }}
              </h2>
              <HelpBubble label="About foreign language runtimes">
                Configure the image, toolchain, environment, and resource envelope
                <code>std.code</code> uses to run this language. Environment values are not secret.
              </HelpBubble>
            </header>

            <EmptyState
              v-if="!activeLanguage"
              icon="box"
              title="Pick a language"
              :loading="loading"
              loading-message="Loading language runtimes…"
            />
            <form
              v-else
              class="grid max-w-3xl gap-3.5 rounded-lg border border-border p-4"
              @submit.prevent="settings.saveLanguage(activeLanguage.language)"
            >
              <header
                class="flex items-center justify-between gap-3 max-md:flex-col max-md:items-stretch"
              >
                <div>
                  <h3 class="m-0 text-sm font-semibold text-fg">{{ activeLanguage.label }}</h3>
                  <p class="mt-1 mb-0 flex flex-wrap gap-2 text-fg-muted">
                    <span class="text-[0.84rem] text-fg-muted">{{ activeLanguage.language }}</span>
                    <span v-if="activeLanguage.aliases.length" class="text-[0.84rem] text-fg-muted"
                      >aliases: {{ activeLanguage.aliases.join(", ") }}</span
                    >
                  </p>
                </div>
                <span
                  class="rounded-md border border-border bg-surface-muted px-2 py-1.5 text-[0.84rem] whitespace-nowrap text-fg-muted"
                  >{{ activeLanguage.defaultImage }}</span
                >
              </header>
              <label class="grid gap-1.5">
                <span class="text-[0.84rem] font-semibold text-fg-muted">Execution</span>
                <select
                  :value="activeLanguage.execution"
                  @change="onLanguageField('execution', $event)"
                >
                  <option value="container">Container</option>
                  <option value="host">Host</option>
                </select>
                <span
                  v-if="auth.systemProfile?.profile === 'distributed'"
                  class="text-sm text-fg-muted"
                >
                  Enterprise uses container execution for this operating profile. The worker selects
                  Docker or Kubernetes.
                </span>
              </label>
              <label class="grid gap-1.5">
                <span class="text-[0.84rem] font-semibold text-fg-muted"
                  >Container image (optional for host)</span
                >
                <input
                  :value="activeLanguage.image"
                  :placeholder="activeLanguage.defaultImage"
                  @input="onLanguageField('image', $event)"
                />
              </label>
              <div class="grid gap-3 md:grid-cols-2">
                <label class="grid gap-1.5">
                  <span class="text-[0.84rem] font-semibold text-fg-muted">Executable</span>
                  <input
                    :value="activeLanguage.executable"
                    required
                    :placeholder="activeLanguage.defaultExecutable"
                    @input="onLanguageField('executable', $event)"
                  />
                </label>
                <label class="grid gap-1.5">
                  <span class="text-[0.84rem] font-semibold text-fg-muted">Environment</span>
                  <textarea
                    :value="activeLanguage.environment_text"
                    class="min-h-[84px] resize-y font-mono"
                    spellcheck="false"
                    placeholder="NAME=value (one per line)"
                    @input="onLanguageField('environment_text', $event)"
                  />
                </label>
                <label class="grid gap-1.5">
                  <span class="text-[0.84rem] font-semibold text-fg-muted">Build arguments</span>
                  <textarea
                    :value="activeLanguage.build_args_text"
                    class="min-h-[84px] resize-y font-mono"
                    spellcheck="false"
                    placeholder="One exact argument per line"
                    @input="onLanguageField('build_args_text', $event)"
                  />
                </label>
                <label class="grid gap-1.5">
                  <span class="text-[0.84rem] font-semibold text-fg-muted">Run arguments</span>
                  <textarea
                    :value="activeLanguage.run_args_text"
                    class="min-h-[84px] resize-y font-mono"
                    spellcheck="false"
                    placeholder="One exact argument per line"
                    @input="onLanguageField('run_args_text', $event)"
                  />
                </label>
              </div>
              <fieldset class="grid gap-3 rounded-md border border-border p-3">
                <legend class="px-1 text-[0.84rem] font-semibold text-fg-muted">
                  Resource limits
                </legend>
                <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                  <label v-for="limit in languageLimits" :key="limit.field" class="grid gap-1.5">
                    <span class="text-[0.84rem] font-semibold text-fg-muted">{{
                      limit.label
                    }}</span>
                    <input
                      :value="activeLanguage[limit.field]"
                      type="number"
                      min="1"
                      step="1"
                      required
                      @input="onLanguageLimit(limit.field, $event)"
                    />
                  </label>
                </div>
              </fieldset>
              <PreparationCommandsEditor
                :model-value="activeLanguage.prepare"
                @update:model-value="
                  settings.updateLanguagePreparation(activeLanguage.language, $event)
                "
              />
              <div
                class="flex items-center justify-between gap-3 max-md:flex-col max-md:items-stretch"
              >
                <span
                  class="rounded-md border border-border bg-surface-muted px-2 py-1.5 text-[0.84rem] whitespace-nowrap text-fg-muted"
                  >config.foreign_languages.{{ activeLanguage.language }}</span
                >
                <button class="btn btn-primary max-md:w-full max-md:justify-center" type="submit">
                  <Icon name="save" />
                  <span>Save</span>
                </button>
              </div>
            </form>
          </template>
        </div>
      </template>
    </SplitPane>
  </section>
</template>
<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import EmptyState from "../components/shared/EmptyState.vue";
import HelpBubble from "../components/shared/HelpBubble.vue";
import Icon from "../components/shared/Icon.vue";
import LoadingSpinner from "../components/shared/LoadingSpinner.vue";
import MobileBackBar from "../components/shared/MobileBackBar.vue";
import PanelHeader from "../components/shared/PanelHeader.vue";
import SplitPane from "../components/shared/SplitPane.vue";
import PreparationCommandsEditor from "../components/shared/PreparationCommandsEditor.vue";
import { useAdminSettingsStore } from "../../ui/adapters/pinia/adminSettings";
import {
  DEFAULT_TAB_OPTIONS,
  useDisplayPreferencesStore,
  type AppTheme,
} from "../../ui/adapters/pinia/displayPreferences";
import { useOperationLoading } from "../composables/useOperationLoading";
import { useAuthStore } from "../adapters/pinia/auth";
import {
  cancelProfileTransition,
  fetchLicenseInstallation,
  fetchSystemProfile,
  installLicense,
  preflightOperatingProfile,
  transitionOperatingProfile,
  type ProfileTransitionPreflight,
  type SystemProfileResponse,
} from "../../core/api/commandCenterApi";

const settings = useAdminSettingsStore();
const prefs = useDisplayPreferencesStore();
const auth = useAuthStore();
const { isLoading: loading } = useOperationLoading([
  "Loading admin settings",
  "Loading server settings",
]);

type ActiveSection = "operating-profile" | "display" | "server" | "languages";
const activeSection = ref<ActiveSection>("operating-profile");
const languagesOpen = ref(true);
const serverOpen = ref(true);
// on mobile the split shows one pane at a time; the rail is the list, the panel is the detail.
const detailActive = ref(false);
const selectedLanguage = ref<string>(settings.languages[0]?.language ?? "");
const selectedServerSection = ref("");
const systemProfile = ref<SystemProfileResponse>();
const installationId = ref("");
const licenseToken = ref("");
const adminUsername = ref("admin");
const adminPassword = ref("");
const preflight = ref<ProfileTransitionPreflight>();
const profileBusy = ref(false);
let profilePoll = 0;

const profileLabel = computed(() =>
  systemProfile.value?.profile === "personal" ? "Local mode" : "Shared mode",
);
const profileDescription = computed(() =>
  systemProfile.value?.profile === "personal"
    ? "Only this machine can reach Runinator. No sign-in or organization setup is required."
    : "People sign in and can use shared resources, execution profiles, and remote agents.",
);
const licenseLabel = computed(() =>
  (systemProfile.value?.license_state ?? "unknown").replaceAll("_", " "),
);
const transitionLabel = computed(() => {
  const state = systemProfile.value?.transition?.state;

  if (state === "draining") {
    return "Finishing current work";
  }

  if (state === "reconfiguring_edge") {
    return "Securing local access";
  }

  if (state === "succeeded") {
    return "Mode changed";
  }

  if (state === "failed") {
    return "Mode change needs attention";
  }

  if (state === "cancelled") {
    return "Mode change cancelled";
  }

  return "Preparing mode change";
});
const canSwitchToTeam = computed(() => {
  const licensed = ["valid", "grace"].includes(systemProfile.value?.license_state ?? "");
  const adminReady =
    (preflight.value?.users ?? 0) > 0 ||
    (adminUsername.value.trim().length > 0 && adminPassword.value.length >= 12);

  return licensed && adminReady && Boolean(preflight.value?.ready) && !profileBusy.value;
});

async function refreshProfile() {
  systemProfile.value = await auth.refreshSystemProfile().catch(() => fetchSystemProfile());
  installationId.value = (await fetchLicenseInstallation()).installation_id;
  const target = systemProfile.value.profile === "personal" ? "team" : "personal";
  preflight.value = await preflightOperatingProfile(target);
}

async function saveLicense() {
  profileBusy.value = true;

  try {
    await installLicense(licenseToken.value.trim());
    licenseToken.value = "";
    await refreshProfile();
  } finally {
    profileBusy.value = false;
  }
}

async function switchToTeam() {
  if (!window.confirm("Enable sign-in and shared network access for this installation?")) {
    return;
  }

  profileBusy.value = true;

  try {
    await transitionOperatingProfile({
      target: "team",
      admin_username: adminUsername.value || undefined,
      admin_password: adminPassword.value || undefined,
    });
    adminPassword.value = "";
    window.location.reload();
  } finally {
    profileBusy.value = false;
  }
}

async function switchToPersonal() {
  const active = preflight.value?.active_runs ?? 0;
  const prompt = `Return to local mode? ${String(active)} active run(s) will be allowed to finish. Shared accounts and resources will be retained but unavailable.`;

  if (!window.confirm(prompt)) {
    return;
  }

  profileBusy.value = true;

  try {
    await transitionOperatingProfile({ target: "personal" });
    await refreshProfile();
  } finally {
    profileBusy.value = false;
  }
}

async function cancelTransition() {
  await cancelProfileTransition();
  await refreshProfile();
}

async function copyInstallationId() {
  await navigator.clipboard.writeText(installationId.value);
}

async function readLicenseFile(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0];

  if (file) {
    licenseToken.value = (await file.text()).trim();
  }
}

const themeOptions: { value: AppTheme; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const tabOptions = DEFAULT_TAB_OPTIONS;

const activeLanguage = computed(() =>
  activeSection.value === "languages"
    ? settings.languages.find((entry) => entry.language === selectedLanguage.value)
    : undefined,
);

const serverSections = computed(() => [
  ...new Set([
    ...settings.serverCatalog.map((definition) => definition.section),
    ...settings.runtimeCatalog.map((definition) => definition.section),
  ]),
]);

// the catalog arrives after mount, so fall back to its first section until one is picked.
const activeServerSection = computed(() =>
  serverSections.value.includes(selectedServerSection.value)
    ? selectedServerSection.value
    : (serverSections.value[0] ?? ""),
);

const activeServerDefinitions = computed(() =>
  settings.serverCatalog.filter((definition) => definition.section === activeServerSection.value),
);

const activeRuntimeDefinitions = computed(() =>
  settings.runtimeCatalog.filter((definition) => definition.section === activeServerSection.value),
);

function selectSection(section: ActiveSection) {
  activeSection.value = section;
  detailActive.value = true;
}

function selectServerSection(section: string) {
  selectedServerSection.value = section;
  selectSection("server");
}

// the catalog can name a section the values payload has not loaded yet, so read defensively.
function serverValue(key: string) {
  const [section, name] = key.split(".");
  const values = settings.serverValues as Record<
    string,
    Record<string, number | boolean> | undefined
  >;

  return values[section]?.[name] ?? "";
}

function selectLanguage(language: string) {
  selectedLanguage.value = language;
  selectSection("languages");
}

function onLanguageField(
  field:
    "execution" | "image" | "environment_text" | "executable" | "build_args_text" | "run_args_text",
  event: Event,
) {
  if (!activeLanguage.value) {
    return;
  }

  const target = event.target as HTMLInputElement | HTMLTextAreaElement;
  settings.updateLanguageField(activeLanguage.value.language, field, target.value);
}

const languageLimits = [
  { field: "memory_mb", label: "Memory (MiB)" },
  { field: "cpu_millis", label: "CPU (millicores)" },
  { field: "pids", label: "Processes" },
  { field: "tmpfs_mb", label: "/tmp (MiB)" },
  { field: "max_output_bytes", label: "Output bytes / stream" },
] as const;

function onLanguageLimit(field: (typeof languageLimits)[number]["field"], event: Event) {
  if (!activeLanguage.value) {
    return;
  }

  settings.updateLanguageLimit(
    activeLanguage.value.language,
    field,
    Number((event.target as HTMLInputElement).value),
  );
}

function onDefaultTabChange(event: Event) {
  prefs.setDefaultTab((event.target as HTMLSelectElement).value);
}

function refreshAll() {
  void refreshProfile();
  void settings.refreshServerSettings();
  void settings.refresh();
}

onMounted(() => {
  void refreshProfile();
  void settings.refreshServerSettings();

  if (!settings.loaded) {
    void settings.refresh();
  }

  profilePoll = window.setInterval(() => {
    if (["draining", "reconfiguring_edge"].includes(systemProfile.value?.transition?.state ?? "")) {
      void refreshProfile();
    }
  }, 2000);
});

onBeforeUnmount(() => {
  window.clearInterval(profilePoll);
});
</script>
