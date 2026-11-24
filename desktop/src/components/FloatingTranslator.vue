<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import { Close, Switch, CopyDocument, Promotion } from '@element-plus/icons-vue'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { translate, copyToClipboard } from '../platform/desktop'

interface Emits {
  close: []
}

const emit = defineEmits<Emits>()

const sourceText = ref('')
const targetText = ref('')
const sourceLang = ref('auto')
const targetLang = ref('zh-CN')
const isTranslating = ref(false)

let currentWindow: ReturnType<typeof getCurrentWebviewWindow> | null = null
try {
  currentWindow = getCurrentWebviewWindow()
} catch {
  
}

const startDrag = async (e: MouseEvent) => {
  if (e.button === 0 && currentWindow) {
    await currentWindow.startDragging()
  }
}

const handleTranslate = async () => {
  if (!sourceText.value.trim()) return
  isTranslating.value = true
  try {
    const res = await translate({
      text: sourceText.value,
      from: sourceLang.value,
      to: targetLang.value,
    })
    targetText.value = res.text
  } catch (error) {
    console.error('Translate failed:', error)
    targetText.value = `[Translate Failed: ${error}]`
  } finally {
    isTranslating.value = false
  }
}

const swapLanguages = () => {
  if (sourceLang.value !== 'auto') {
    const temp = sourceLang.value
    sourceLang.value = targetLang.value
    targetLang.value = temp
    if (targetText.value && !isTranslating.value) {
      sourceText.value = targetText.value
      handleTranslate()
    }
  }
}

const copyResult = async () => {
  if (!targetText.value) return
  try {
    await copyToClipboard(targetText.value)
    ElMessage.success('Copied')
  } catch {
    navigator.clipboard.writeText(targetText.value)
    ElMessage.success('Copied')
  }
}

const handleExtractedText = (event: Event) => {
  const customEvt = event as CustomEvent<string>
  if (customEvt.detail) {
    sourceText.value = customEvt.detail
    handleTranslate()
  }
}

const handleKeyDown = (e: KeyboardEvent) => {
  if (e.key === 'Escape') {
    emit('close')
  } else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
    handleTranslate()
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeyDown)
  window.addEventListener('fluentread-extracted-text', handleExtractedText)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown)
  window.removeEventListener('fluentread-extracted-text', handleExtractedText)
})
</script>

<template>
  <div class="floating-translator">
    <div class="header" data-tauri-drag-region @mousedown="startDrag">
      <div class="title" data-tauri-drag-region>
        <span class="icon">🌐</span>
        <span class="text">FluentRead 翻译</span>
      </div>
      <div class="header-actions">
        <el-button size="small" circle @click="$emit('close')" title="Minimize to the system tray (Esc)">
          <el-icon><Close /></el-icon>
        </el-button>
      </div>
    </div>

    <div class="content">
      <div class="lang-row">
        <el-select v-model="sourceLang" size="small" style="flex: 1">
          <el-option label="Automatic Detection" value="auto" />
          <el-option label="英语 (en)" value="en" />
          <el-option label="中文 (zh-CN)" value="zh-CN" />
          <el-option label="日语 (ja)" value="ja" />
          <el-option label="韩语 (ko)" value="ko" />
          <el-option label="法语 (fr)" value="fr" />
          <el-option label="德语 (de)" value="de" />
          <el-option label="西班牙语 (es)" value="es" />
        </el-select>

        <el-button
          size="small"
          circle
          :disabled="sourceLang === 'auto'"
          @click="swapLanguages"
          title="Language Swap"
        >
          <el-icon><Switch /></el-icon>
        </el-button>

        <el-select v-model="targetLang" size="small" style="flex: 1">
          <el-option label="中文 (zh-CN)" value="zh-CN" />
          <el-option label="英语 (en)" value="en" />
          <el-option label="日语 (ja)" value="ja" />
          <el-option label="韩语 (ko)" value="ko" />
          <el-option label="法语 (fr)" value="fr" />
          <el-option label="德语 (de)" value="de" />
          <el-option label="西班牙语 (es)" value="es" />
        </el-select>
      </div>

      <div class="input-area">
        <el-input
          v-model="sourceText"
          type="textarea"
          :rows="4"
          resize="none"
          placeholder="Type or paste text，Press Ctrl+Enter Translating..."
        />
      </div>

      <div class="action-row">
        <el-button
          type="primary"
          size="default"
          :loading="isTranslating"
          :icon="Promotion"
          @click="handleTranslate"
          style="width: 100%"
        >
          Translate
        </el-button>
      </div>

      <div v-if="targetText" class="output-section">
        <div class="output-header">
          <span class="label">Translation Result: </span>
          <el-button size="small" text :icon="CopyDocument" @click="copyResult">
            Copy
          </el-button>
        </div>
        <div class="output-box">{{ targetText }}</div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.floating-translator {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--el-bg-color-overlay, #ffffff);
  border-radius: 12px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.25);
  border: 1px solid var(--el-border-color-light, #e4e7ed);
  overflow: hidden;
  box-sizing: border-box;
}

.header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 14px;
  background: var(--el-fill-color-light, #f5f7fa);
  border-bottom: 1px solid var(--el-border-color-light, #e4e7ed);
  cursor: grab;
  user-select: none;
}

.header:active {
  cursor: grabbing;
}

.title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 600;
  font-size: 14px;
  color: var(--el-text-color-primary, #303133);
}

.content {
  flex: 1;
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow-y: auto;
}

.lang-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.input-area {
  flex-shrink: 0;
}

.action-row {
  flex-shrink: 0;
}

.output-section {
  display: flex;
  flex-direction: column;
  gap: 6px;
  flex: 1;
  min-height: 80px;
}

.output-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.output-header .label {
  font-size: 12px;
  font-weight: 500;
  color: var(--el-text-color-secondary, #909399);
}

.output-box {
  background: var(--el-fill-color-light, #f5f7fa);
  border: 1px solid var(--el-border-color-extra-light, #f0f2f5);
  border-radius: 8px;
  padding: 10px 12px;
  font-size: 14px;
  line-height: 1.6;
  color: var(--el-text-color-primary, #303133);
  white-space: pre-wrap;
  word-break: break-word;
  max-height: 200px;
  overflow-y: auto;
}
</style>
