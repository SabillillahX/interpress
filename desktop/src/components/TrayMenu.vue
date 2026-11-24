<script setup lang="ts">
interface Emits {
  'show-floating': []
  'open-settings': []
  quit: []
}
defineEmits<Emits>()
</script>

<template>
  <!-- System tray is handled by Tauri backend, this component is for reference -->
  <div style="display: none;"></div>
</template>