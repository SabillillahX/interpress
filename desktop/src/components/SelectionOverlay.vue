<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import type { ExtractTextResponse } from '../platform/desktop'

interface Props {
  active?: boolean
  onRegionSelect?: (region: { x: number; y: number; width: number; height: number }) => void
  onCancel: () => void
  onTextExtracted: (result: ExtractTextResponse) => void
}

interface Emits {
  'update:active': [boolean]
  'region-select': [{ x: number; y: number; width: number; height: number }]
  'cancel': []
  'text-extracted': [ExtractTextResponse]
}

const props = withDefaults(defineProps<Props>(), {
  active: false,
})
const emit = defineEmits<Emits>()

const isSelecting = ref(false)
const selectionStart = ref({ x: 0, y: 0 })
const selectionEnd = ref({ x: 0, y: 0 })
const selectionRect = ref({ x: 0, y: 0, width: 0, height: 0 })
const showCrosshair = ref(false)
const crosshairPos = ref({ x: 0, y: 0 })
const isExtracting = ref(false)
const extractMethod = ref<'accessibility' | 'clipboard' | 'ocr'>('accessibility')

const magnifierCanvas = ref<HTMLCanvasElement | null>(null)
const magnifierCtx = ref<CanvasRenderingContext2D | null>(null)
const MAGNIFIER_SIZE = 120

const startSelection = (e: MouseEvent) => {
  if (!props.active) return
  isSelecting.value = true
  selectionStart.value = { x: e.clientX, y: e.clientY }
  selectionEnd.value = { x: e.clientX, y: e.clientY }
  updateSelectionRect()
  document.addEventListener('mousemove', onMouseMove)
  document.addEventListener('mouseup', onMouseUp)
  document.addEventListener('keydown', onKeyDown)
  document.body.style.cursor = 'crosshair'
  document.body.style.userSelect = 'none'
}

const onMouseMove = (e: MouseEvent) => {
  if (!isSelecting.value) return
  selectionEnd.value = { x: e.clientX, y: e.clientY }
  updateSelectionRect()
  updateCrosshair(e)
}

const onMouseUp = () => {
  if (!isSelecting.value) return
  isSelecting.value = false
  document.removeEventListener('mousemove', onMouseMove)
  document.removeEventListener('mouseup', onMouseUp)
  document.removeEventListener('keydown', onKeyDown)
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
  showCrosshair.value = false

  const rect = selectionRect.value
  if (rect.width > 10 && rect.height > 10) {
    captureAndExtract(rect)
  } else {
    emit('cancel')
  }
}

const onKeyDown = (e: KeyboardEvent) => {
  if (e.key === 'Escape') {
    cancelSelection()
  } else if (e.key === 'Enter' && isSelecting.value) {
    const rect = selectionRect.value
    if (rect.width > 10 && rect.height > 10) {
      captureAndExtract(rect)
    }
  }
}

const cancelSelection = () => {
  isSelecting.value = false
  showCrosshair.value = false
  document.removeEventListener('mousemove', onMouseMove)
  document.removeEventListener('mouseup', onMouseUp)
  document.removeEventListener('keydown', onKeyDown)
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
  emit('cancel')
}

const updateSelectionRect = () => {
  const start = selectionStart.value
  const end = selectionEnd.value
  selectionRect.value = {
    x: Math.min(start.x, end.x),
    y: Math.min(start.y, end.y),
    width: Math.abs(end.x - start.x),
    height: Math.abs(end.y - start.y),
  }
}

const updateCrosshair = (e: MouseEvent) => {
  showCrosshair.value = true
  crosshairPos.value = { x: e.clientX, y: e.clientY }
}

const showToolbar = ref(false)
const toolbarPosition = ref({ x: 0, y: 0 })
const capturedImageData = ref<string | null>(null)

const captureAndExtract = async (region: { x: number; y: number; width: number; height: number }) => {
  isExtracting.value = true
  extractMethod.value = 'accessibility'

  try {
    extractMethod.value = 'accessibility'
    const { extractText } = await import('../platform/desktop')
    let result = await extractText({ strategy: 'atspi' })

    if (result.success && result.text.trim()) {
      emit('text-extracted', result)
      return
    }

    extractMethod.value = 'clipboard'
    result = await extractText({ strategy: 'clipboard' })

    if (result.success && result.text.trim()) {
      emit('text-extracted', result)
      return
    }

    // Capture screenshot first, then show toolbar for OCR/annotation
    extractMethod.value = 'ocr'
    const { captureScreenshot } = await import('../platform/desktop')

    const screenshotResult = await captureScreenshot({ mode: 'region', region })
    if (!screenshotResult.success || !screenshotResult.data) {
      throw new Error('Failed to capture screenshot')
    }

    capturedImageData.value = screenshotResult.data
    // Position toolbar below the selection
    toolbarPosition.value = {
      x: region.x + region.width / 2,
      y: region.y + region.height + 10
    }
    showToolbar.value = true
    isExtracting.value = false
  } catch (error) {
    console.error('Text extraction failed:', error)
    emit('text-extracted', {
      text: '',
      source: 'error',
      success: false,
      error: error instanceof Error ? error.message : 'Unknown error',
    })
    isExtracting.value = false
    emit('update:active', false)
  }
}

const handleToolbarAction = async (action: 'ocr' | 'translate' | 'copy' | 'save' | 'cancel') => {
  if (action === 'cancel') {
    showToolbar.value = false
    capturedImageData.value = null
    emit('cancel')
    return
  }

  if (!capturedImageData.value) return

  isExtracting.value = true
  showToolbar.value = false

  try {
    if (action === 'ocr' || action === 'translate') {
      const { ocrFromImage } = await import('../platform/desktop')
      const ocrResult = await ocrFromImage({
        image_base64: capturedImageData.value,
        language: 'chi_sim+eng',
      })

      if (ocrResult.success && ocrResult.text.trim()) {
        if (action === 'translate') {
          // Emit for translation - floating window will pick it up
          emit('text-extracted', {
            text: ocrResult.text,
            source: 'ocr',
            language: ocrResult.language,
            success: true,
            error: undefined,
          })
        } else {
          // Just OCR - copy to clipboard and show result
          const { copyToClipboard } = await import('../platform/desktop')
          await copyToClipboard(ocrResult.text)
          emit('text-extracted', {
            text: ocrResult.text,
            source: 'ocr',
            language: ocrResult.language,
            success: true,
            error: undefined,
          })
        }
      } else {
        throw new Error(ocrResult.error || 'OCR failed')
      }
    } else if (action === 'copy') {
      const { copyToClipboard } = await import('../platform/desktop')
      await copyToClipboard(capturedImageData.value)
      // Show success feedback
    } else if (action === 'save') {
      // Save to file - use Tauri dialog
      const { saveImage } = await import('../platform/desktop')
      await saveImage(capturedImageData.value)
    }

    capturedImageData.value = null
  } catch (error) {
    console.error('Toolbar action failed:', error)
    emit('text-extracted', {
      text: '',
      source: 'error',
      success: false,
      error: error instanceof Error ? error.message : 'Unknown error',
    })
  } finally {
    isExtracting.value = false
    if (action !== 'copy' && action !== 'save') {
      emit('update:active', false)
    }
  }
}

onMounted(() => {
  if (magnifierCanvas.value) {
    magnifierCtx.value = magnifierCanvas.value.getContext('2d')
  }
})

onUnmounted(() => {
  document.removeEventListener('mousemove', onMouseMove)
  document.removeEventListener('mouseup', onMouseUp)
  document.removeEventListener('keydown', onKeyDown)
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
})
</script>

<template>
  <div
    v-if="active"
    class="selection-overlay"
    @mousedown="startSelection"
    @mousemove="updateCrosshair"
    @click.right.prevent="cancelSelection"
  >
    <div class="overlay-bg" />

    <div
      v-if="selectionRect.width > 0 && selectionRect.height > 0 && !showToolbar"
      class="selection-rect"
      :style="{
        left: selectionRect.x + 'px',
        top: selectionRect.y + 'px',
        width: selectionRect.width + 'px',
        height: selectionRect.height + 'px',
      }"
    >
      <div class="handle tl" />
      <div class="handle tr" />
      <div class="handle bl" />
      <div class="handle br" />

      <div class="dimension-label">
        {{ selectionRect.width }} × {{ selectionRect.height }}
      </div>
    </div>

    <div
      v-if="showToolbar"
      class="screenshot-toolbar"
      :style="{
        left: toolbarPosition.x + 'px',
        top: toolbarPosition.y + 'px',
      }"
    >
      <div class="toolbar-buttons">
        <button class="toolbar-btn" @click="handleToolbarAction('ocr')" title="OCR & Copy Text">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
            <polyline points="14 2 14 8 20 8"/>
            <line x1="16" y1="13" x2="8" y2="13"/>
            <line x1="16" y1="17" x2="8" y2="17"/>
            <polyline points="10 9 9 9 8 9"/>
          </svg>
        </button>
        <button class="toolbar-btn" @click="handleToolbarAction('translate')" title="OCR & Translate">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M4 5a2 2 0 0 1 2-2h14"/>
            <path d="M4 10a2 2 0 0 1 2-2h4"/>
            <path d="M9 14a2 2 0 0 1 2-2h6"/>
            <path d="M4 19a2 2 0 0 1 2-2h6"/>
            <path d="M18 14c0 4-2 6-4 6"/>
            <path d="M12 18h.01"/>
          </svg>
        </button>
        <button class="toolbar-btn" @click="handleToolbarAction('copy')" title="Copy Image">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <rect x="9" y="9" width="13" height="13" rx="2" ry="2"/>
            <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
          </svg>
        </button>
        <button class="toolbar-btn" @click="handleToolbarAction('save')" title="Save Image">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/>
            <polyline points="17 21 17 13 7 13 7 21"/>
            <polyline points="7 3 7 8 15 8"/>
          </svg>
        </button>
        <button class="toolbar-btn cancel" @click="handleToolbarAction('cancel')" title="Cancel">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <line x1="18" y1="6" x2="6" y2="18"/>
            <line x1="6" y1="6" x2="18" y2="18"/>
          </svg>
        </button>
      </div>
    </div>

    <div
      v-if="showCrosshair && !isSelecting && !showToolbar"
      class="crosshair"
      :style="{
        left: crosshairPos.x + 'px',
        top: crosshairPos.y + 'px',
      }"
    >
      <div class="crosshair-h" />
      <div class="crosshair-v" />
      <div class="crosshair-coords">
        {{ crosshairPos.x }}, {{ crosshairPos.y }}
      </div>
    </div>

    <canvas
      ref="magnifierCanvas"
      v-if="showCrosshair && isSelecting"
      class="magnifier"
      :style="{
        left: crosshairPos.x + 20 + 'px',
        top: crosshairPos.y + 20 + 'px',
      }"
      :width="MAGNIFIER_SIZE"
      :height="MAGNIFIER_SIZE"
    />

    <div class="instructions" v-if="!showToolbar">
      <div class="instruction-row">
        <kbd>Drag</kbd> <span>Select region</span>
      </div>
      <div class="instruction-row">
        <kbd>Enter</kbd> <span>Confirm</span>
      </div>
      <div class="instruction-row">
        <kbd>Esc</kbd> <span>Cancel</span>
      </div>
      <div class="instruction-row">
        <kbd>Right Click</kbd> <span>Cancel</span>
      </div>
    </div>

    <div v-if="isExtracting" class="extraction-progress">
      <div class="spinner" />
      <span>Extracting text via {{ extractMethod }}...</span>
    </div>
  </div>
</template>

<style scoped>
.selection-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100vw;
  height: 100vh;
  z-index: 2147483647;
  pointer-events: auto;
  cursor: crosshair;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
}

.overlay-bg {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background: rgba(0, 0, 0, 0.3);
  backdrop-filter: blur(1px);
}

.selection-rect {
  position: absolute;
  border: 2px solid #fff;
  box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.4), 0 0 20px rgba(0, 0, 0, 0.5);
  background: transparent;
  pointer-events: none;
}

.handle {
  position: absolute;
  width: 12px;
  height: 12px;
  background: #fff;
  border: 2px solid #409eff;
  border-radius: 50%;
  transform: translate(-50%, -50%);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
}

.handle.tl { top: 0; left: 0; }
.handle.tr { top: 0; right: 0; }
.handle.bl { bottom: 0; left: 0; }
.handle.br { bottom: 0; right: 0; }

.dimension-label {
  position: absolute;
  top: -28px;
  left: 0;
  background: #409eff;
  color: #fff;
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
}

.crosshair {
  position: absolute;
  pointer-events: none;
  transform: translate(-50%, -50%);
  z-index: 1000;
}

.crosshair-h,
.crosshair-v {
  position: absolute;
  background: #fff;
  box-shadow: 0 0 4px rgba(0, 0, 0, 0.5);
}

.crosshair-h {
  width: 100vw;
  height: 1px;
  top: 50%;
  left: -50vw;
  transform: translateY(-50%);
}

.crosshair-v {
  width: 1px;
  height: 100vh;
  left: 50%;
  top: -50vh;
  transform: translateX(-50%);
}

.crosshair-coords {
  position: absolute;
  top: -28px;
  left: 10px;
  background: #333;
  color: #fff;
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 11px;
  font-family: monospace;
  white-space: nowrap;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
}

.magnifier {
  position: absolute;
  border: 2px solid #409eff;
  border-radius: 8px;
  box-shadow: 0 4px 20px rgba(0, 0, 0, 0.4);
  pointer-events: none;
  z-index: 1001;
  image-rendering: pixelated;
  image-rendering: crisp-edges;
}

.instructions {
  position: fixed;
  bottom: 40px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  gap: 24px;
  background: rgba(0, 0, 0, 0.85);
  color: #fff;
  padding: 16px 24px;
  border-radius: 12px;
  font-size: 13px;
  backdrop-filter: blur(8px);
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.3);
  border: 1px solid rgba(255, 255, 255, 0.1);
  z-index: 1000;
}

.instruction-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.instruction-row kbd {
  background: rgba(255, 255, 255, 0.2);
  border: 1px solid rgba(255, 255, 255, 0.3);
  border-radius: 4px;
  padding: 2px 8px;
  font-family: monospace;
  font-size: 11px;
  min-width: 48px;
  text-align: center;
}

.extraction-progress {
  position: fixed;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  background: rgba(0, 0, 0, 0.9);
  color: #fff;
  padding: 24px 32px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  gap: 16px;
  font-size: 14px;
  backdrop-filter: blur(8px);
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
  border: 1px solid rgba(255, 255, 255, 0.1);
  z-index: 1002;
}

.spinner {
  width: 24px;
  height: 24px;
  border: 3px solid rgba(255, 255, 255, 0.2);
  border-top-color: #409eff;
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.screenshot-toolbar {
  position: absolute;
  transform: translateX(-50%);
  z-index: 1003;
  pointer-events: auto;
}

.toolbar-buttons {
  display: flex;
  gap: 8px;
  background: rgba(0, 0, 0, 0.9);
  padding: 8px;
  border-radius: 8px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
  border: 1px solid rgba(255, 255, 255, 0.1);
  backdrop-filter: blur(8px);
}

.toolbar-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: #fff;
  cursor: pointer;
  transition: background 0.15s, transform 0.1s;
}

.toolbar-btn:hover {
  background: rgba(255, 255, 255, 0.15);
  transform: scale(1.05);
}

.toolbar-btn:active {
  transform: scale(0.95);
}

.toolbar-btn.cancel:hover {
  background: rgba(239, 68, 68, 0.3);
}

.toolbar-btn svg {
  width: 20px;
  height: 20px;
}
</style>