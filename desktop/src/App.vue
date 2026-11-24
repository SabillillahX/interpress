<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import FloatingTranslator from './components/FloatingTranslator.vue'
import SettingsWindow from './components/SettingsWindow.vue'
import SelectionOverlay from './components/SelectionOverlay.vue'
import { listen, extractText } from './platform/desktop'
import type { ExtractTextResponse } from './platform/desktop'

let currentWindow: ReturnType<typeof getCurrentWebviewWindow> | null = null
try {
  currentWindow = getCurrentWebviewWindow()
} catch (e) {
  console.warn('getCurrentWebviewWindow not available outside Tauri runtime:', e)
}

const windowLabel = ref(currentWindow?.label || 'main')
const showSelectionOverlay = ref(false)

const handleClose = async () => {
  if (currentWindow) {
    await currentWindow.hide()
  }
}

const onSelectionCancel = () => {
  showSelectionOverlay.value = false
}

const onTextExtracted = async (result: ExtractTextResponse) => {
  showSelectionOverlay.value = false
  if (result.success && result.text) {
    if (currentWindow) {
      await currentWindow.show()
      await currentWindow.setFocus()
    }
    window.dispatchEvent(new CustomEvent('fluentread-extracted-text', { detail: result.text }))
  } else if (result.error) {
    console.error('Text extraction failed:', result.error)
  }
}

onMounted(async () => {
  try {
    await listen('tray-left-click', async () => {
      if (currentWindow && windowLabel.value === 'main') {
        const isVis = await currentWindow.isVisible()
        if (isVis) {
          await currentWindow.hide()
        } else {
          await currentWindow.show()
          await currentWindow.setFocus()
        }
      }
    })

    await listen('start-screenshot-ocr', () => {
      if (windowLabel.value === 'main') {
        showSelectionOverlay.value = true
      }
    })

    await listen('clipboard-translate', async () => {
      if (windowLabel.value === 'main') {
        try {
          const extractResult = await extractText({ strategy: 'clipboard' })
          if (extractResult.success && extractResult.text) {
            if (currentWindow) {
              await currentWindow.show()
              await currentWindow.setFocus()
            }
            window.dispatchEvent(new CustomEvent('fluentread-extracted-text', { detail: extractResult.text }))
          }
        } catch (e) {
          console.error('Clipboard translate failed:', e)
        }
      }
    })
  } catch (e) {
    console.warn('Tauri event listeners registration skipped or failed:', e)
  }
})
</script>

<template>
  <main class="app-root" :class="{ 'is-transparent': windowLabel === 'main' }">
    <template v-if="windowLabel === 'settings'">
      <SettingsWindow @close="handleClose" />
    </template>
    <template v-else>
      <FloatingTranslator @close="handleClose" />
      <SelectionOverlay
        v-if="showSelectionOverlay"
        v-model:active="showSelectionOverlay"
        @cancel="onSelectionCancel"
        @text-extracted="onTextExtracted"
      />
    </template>
  </main>
</template>

<style scoped>
.app-root {
  width: 100vw;
  height: 100vh;
  margin: 0;
  padding: 0;
  box-sizing: border-box;
  overflow: hidden;
}

.is-transparent {
  background: transparent !important;
  padding: 6px;
}
</style>
