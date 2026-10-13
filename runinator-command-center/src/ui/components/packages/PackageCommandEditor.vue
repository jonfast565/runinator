<template>
  <div class="grid gap-2 rounded-md border border-border-subtle p-3">
    <div class="flex items-center gap-2">
      <strong class="flex-1 text-xs">{{ label }}</strong>
      <Button size="sm" :disabled="disabled" @click="emit('remove')">Remove command</Button>
    </div>
    <div v-for="(argument, index) in modelValue" :key="index" class="flex items-center gap-2">
      <label class="grid min-w-0 flex-1 gap-1 text-xs text-fg-muted">
        {{ index === 0 ? "Executable" : "Argument " + String(index) }}
        <input
          class="w-full font-mono"
          :value="argument"
          :disabled="disabled"
          :aria-label="label + (index === 0 ? ' executable' : ' argument ' + String(index))"
          @input="update(index, ($event.target as HTMLInputElement).value)"
        />
      </label>
      <Button
        v-if="index > 0"
        size="sm"
        :disabled="disabled"
        @click="
          emit(
            'update:modelValue',
            modelValue.filter((_, at) => at !== index),
          )
        "
        >Remove argument</Button
      >
    </div>
    <Button
      class="justify-self-start"
      size="sm"
      :disabled="disabled"
      @click="emit('update:modelValue', [...modelValue, ''])"
      >Add argument</Button
    >
  </div>
</template>
<script setup lang="ts">
import Button from "../shared/Button.vue";
const props = defineProps<{ modelValue: string[]; label: string; disabled?: boolean }>();
const emit = defineEmits<{ "update:modelValue": [command: string[]]; remove: [] }>();

function update(index: number, value: string) {
  emit(
    "update:modelValue",
    props.modelValue.map((argument, at) => (at === index ? value : argument)),
  );
}
</script>
