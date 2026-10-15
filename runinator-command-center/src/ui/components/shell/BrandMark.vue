<template>
  <span class="brand-mark" aria-hidden="true">
    <img class="brand-mark-glyph" src="/icon.png" width="24" height="24" alt="" />
  </span>
</template>

<script setup lang="ts"></script>

<style scoped>
.brand-mark {
  display: grid;
  flex: 0 0 auto;
  width: 24px;
  height: 24px;
  place-items: center;
}

.brand-mark-glyph {
  display: block;
  border-radius: 0;
}
</style>
