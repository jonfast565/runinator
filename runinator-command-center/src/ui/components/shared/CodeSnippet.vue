<template>
  <pre
    class="code-snippet"
    tabindex="0"
    :aria-label="label"
  ><code><span v-for="(token, index) in tokens" :key="index" :class="token.className">{{ token.text }}</span></code></pre>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { codeSnippetTokens } from "../../adapters/codemirror/code-snippet";
const props = defineProps<{ source: string; language: "rust" | "rexrap"; label: string }>();
const tokens = computed(() => codeSnippetTokens(props.source, props.language));
</script>

<style scoped>
.code-snippet {
  margin: 0;
  padding: 1rem;
  min-width: 0;
  max-width: 100%;
  overflow-x: auto;
  border: 1px solid var(--color-border-subtle);
  border-radius: 0;
  background: var(--color-surface-subtle);
  font-size: var(--text-label);
  line-height: 1.8;
  white-space: pre;
  tab-size: 4;
  scrollbar-gutter: stable;
}
.code-snippet :deep(.tok-keyword),
.code-snippet :deep(.tok-meta) {
  color: var(--color-accent-text);
  font-weight: var(--weight-semibold);
}
.code-snippet :deep(.tok-typeName),
.code-snippet :deep(.tok-className),
.code-snippet :deep(.tok-namespace) {
  color: var(--color-info-fg);
}
.code-snippet :deep(.tok-string) {
  color: var(--color-success-fg);
}
.code-snippet :deep(.tok-number),
.code-snippet :deep(.tok-bool),
.code-snippet :deep(.tok-atom),
.code-snippet :deep(.tok-null) {
  color: var(--color-warning-fg);
}
.code-snippet :deep(.tok-comment) {
  color: var(--color-fg-muted);
  font-style: italic;
}
.code-snippet :deep(.tok-variableName.tok-function),
.code-snippet :deep(.tok-propertyName.tok-function) {
  color: var(--color-accent-text);
}
</style>
