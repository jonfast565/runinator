<template>
  <fieldset class="grid min-w-0 gap-3">
    <legend class="text-[0.84rem] font-semibold text-fg-muted">Preparation commands</legend>
    <p class="text-sm text-fg-muted">
      Commands run in order when the environment is first prepared.
    </p>
    <div
      v-for="(command, commandIndex) in modelValue"
      :key="commandIndex"
      class="grid min-w-0 gap-3 rounded-md border border-border p-3"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span class="text-sm font-semibold">Command {{ commandIndex + 1 }}</span>
        <button class="btn btn-secondary" type="button" @click="removeCommand(commandIndex)">
          Remove command
        </button>
      </div>
      <label v-for="(argument, argumentIndex) in command" :key="argumentIndex" class="grid gap-1.5">
        <span class="text-sm text-fg-muted">{{
          argumentIndex === 0 ? "Executable" : `Argument ${argumentIndex}`
        }}</span>
        <div class="flex min-w-0 items-start gap-2 max-sm:flex-col">
          <textarea
            :value="argument"
            class="min-h-[40px] min-w-0 flex-1 resize-y font-mono max-sm:w-full"
            :rows="argument.includes('\n') ? 4 : 1"
            :required="argumentIndex === 0"
            :aria-label="`Command ${commandIndex + 1} ${argumentIndex === 0 ? 'executable' : `argument ${argumentIndex}`}`"
            spellcheck="false"
            @input="updateArgument(commandIndex, argumentIndex, $event)"
          />
          <button
            v-if="argumentIndex > 0"
            class="btn btn-secondary"
            type="button"
            @click="removeArgument(commandIndex, argumentIndex)"
          >
            Remove argument
          </button>
        </div>
      </label>
      <button
        class="btn btn-secondary justify-self-start"
        type="button"
        @click="addArgument(commandIndex)"
      >
        Add argument
      </button>
    </div>
    <button
      class="btn btn-secondary justify-self-start"
      type="button"
      @click="emit('update:modelValue', [...modelValue, ['']])"
    >
      Add command
    </button>
  </fieldset>
</template>

<script setup lang="ts">
const props = defineProps<{ modelValue: string[][] }>();
const emit = defineEmits<{ "update:modelValue": [value: string[][]] }>();

function updateArgument(commandIndex: number, argumentIndex: number, event: Event) {
  const value = (event.target as HTMLTextAreaElement).value;
  emit(
    "update:modelValue",
    props.modelValue.map((command, index) =>
      index === commandIndex
        ? command.map((argument, position) => (position === argumentIndex ? value : argument))
        : [...command],
    ),
  );
}

function removeArgument(commandIndex: number, argumentIndex: number) {
  emit(
    "update:modelValue",
    props.modelValue.map((command, index) =>
      index === commandIndex
        ? command.filter((_, position) => position !== argumentIndex)
        : [...command],
    ),
  );
}

function addArgument(commandIndex: number) {
  emit(
    "update:modelValue",
    props.modelValue.map((command, index) =>
      index === commandIndex ? [...command, ""] : [...command],
    ),
  );
}

function removeCommand(commandIndex: number) {
  emit(
    "update:modelValue",
    props.modelValue.filter((_, index) => index !== commandIndex).map((command) => [...command]),
  );
}
</script>
