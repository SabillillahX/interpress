<!--
  @file desktop/src/components/SettingsWindow.vue
  @description 桌面应用设置窗口组件，管理通用偏好、翻译服务、OCR 引擎与界面外观
  @module desktop/ui/components
  @boundary 仅供桌面应用前端使用，持久化设置到后端 Store/SQLite
-->
<script setup lang="ts">
import { ref, reactive, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import { Close, Setting, Document, Picture, Monitor } from '@element-plus/icons-vue'
import { getSettings, saveSettings as saveSettingsApi } from '../platform/desktop'
import type { AppSettings } from '../platform/desktop'

interface Emits {
  close: []
}

const emit = defineEmits<Emits>()

const activeTab = ref('general')
const settings = reactive<AppSettings>({
  general: {
    startAtLogin: false,
    showInTray: true,
    globalHotkey: 'Ctrl+Shift+T',
  },
  translation: {
    defaultSourceLang: 'auto',
    defaultTargetLang: 'zh-CN',
    preferredService: 'google',
  },
  ocr: {
    engine: 'tesseract',
    language: 'chi_sim+eng',
  },
  appearance: {
    theme: 'system',
    fontSize: 14,
  },
})

const tabs = [
  { name: 'general', label: '常规设置', icon: Setting },
  { name: 'translation', label: '翻译偏好', icon: Document },
  { name: 'ocr', label: 'OCR 设置', icon: Picture },
  { name: 'appearance', label: '界面外观', icon: Monitor },
]

onMounted(async () => {
  try {
    const loaded = await getSettings()
    if (loaded) {
      if (loaded.general) Object.assign(settings.general, loaded.general)
      if (loaded.translation) Object.assign(settings.translation, loaded.translation)
      if (loaded.ocr) Object.assign(settings.ocr, loaded.ocr)
      if (loaded.appearance) Object.assign(settings.appearance, loaded.appearance)
    }
  } catch (e) {
    console.warn('Load settings failed, using defaults:', e)
  }
})

const saveSettings = async () => {
  try {
    await saveSettingsApi(settings)
    ElMessage.success('设置已保存')
    emit('close')
  } catch (error) {
    ElMessage.error(`保存失败: ${error}`)
  }
}

const resetSettings = () => {
  settings.general.startAtLogin = false
  settings.general.showInTray = true
  settings.general.globalHotkey = 'Ctrl+Shift+T'
  settings.translation.defaultSourceLang = 'auto'
  settings.translation.defaultTargetLang = 'zh-CN'
  settings.translation.preferredService = 'google'
  settings.ocr.engine = 'tesseract'
  settings.ocr.language = 'chi_sim+eng'
  settings.appearance.theme = 'system'
  settings.appearance.fontSize = 14
  ElMessage.info('已恢复默认设置')
}
</script>

<template>
  <div class="settings-window">
    <div class="header">
      <h2>FluentRead 设置</h2>
      <el-button circle size="small" @click="$emit('close')">
        <el-icon><Close /></el-icon>
      </el-button>
    </div>
    <div class="body">
      <div class="sidebar">
        <el-menu
          :default-active="activeTab"
          class="el-menu-vertical"
          @select="activeTab = $event"
        >
          <el-menu-item v-for="tab in tabs" :key="tab.name" :index="tab.name">
            <el-icon><component :is="tab.icon" /></el-icon>
            <span>{{ tab.label }}</span>
          </el-menu-item>
        </el-menu>
      </div>
      <div class="content">
        <div v-if="activeTab === 'general'" class="tab-panel">
          <h3>常规设置</h3>
          <el-form :model="settings.general" label-width="120px">
            <el-form-item label="开机启动">
              <el-switch v-model="settings.general.startAtLogin" />
            </el-form-item>
            <el-form-item label="显示托盘图标">
              <el-switch v-model="settings.general.showInTray" />
            </el-form-item>
            <el-form-item label="全局热键">
              <el-input v-model="settings.general.globalHotkey" placeholder="例如 Ctrl+Shift+T" style="width: 240px" />
            </el-form-item>
          </el-form>
        </div>
        <div v-if="activeTab === 'translation'" class="tab-panel">
          <h3>翻译偏好</h3>
          <el-form :model="settings.translation" label-width="140px">
            <el-form-item label="默认源语言">
              <el-select v-model="settings.translation.defaultSourceLang" style="width: 200px">
                <el-option label="自动检测" value="auto" />
                <el-option label="英语 (en)" value="en" />
                <el-option label="中文 (zh-CN)" value="zh-CN" />
                <el-option label="日语 (ja)" value="ja" />
                <el-option label="韩语 (ko)" value="ko" />
              </el-select>
            </el-form-item>
            <el-form-item label="默认目标语言">
              <el-select v-model="settings.translation.defaultTargetLang" style="width: 200px">
                <el-option label="中文 (zh-CN)" value="zh-CN" />
                <el-option label="英语 (en)" value="en" />
                <el-option label="日语 (ja)" value="ja" />
                <el-option label="韩语 (ko)" value="ko" />
              </el-select>
            </el-form-item>
            <el-form-item label="翻译服务提供商">
              <el-select v-model="settings.translation.preferredService" style="width: 200px">
                <el-option label="Google 翻译" value="google" />
                <el-option label="DeepL" value="deepl" />
                <el-option label="微软翻译" value="microsoft" />
                <el-option label="DeepLX (免费)" value="deeplx" />
              </el-select>
            </el-form-item>
          </el-form>
        </div>
        <div v-if="activeTab === 'ocr'" class="tab-panel">
          <h3>OCR 设置</h3>
          <el-form :model="settings.ocr" label-width="120px">
            <el-form-item label="OCR 引擎">
              <el-select v-model="settings.ocr.engine" style="width: 200px">
                <el-option label="Tesseract (本地)" value="tesseract" />
                <el-option label="PaddleOCR (本地)" value="paddleocr" />
                <el-option label="云端 API" value="cloud" />
              </el-select>
            </el-form-item>
            <el-form-item label="识别语言">
              <el-input v-model="settings.ocr.language" placeholder="例如 chi_sim+eng" style="width: 300px" />
            </el-form-item>
          </el-form>
        </div>
        <div v-if="activeTab === 'appearance'" class="tab-panel">
          <h3>界面外观</h3>
          <el-form :model="settings.appearance" label-width="120px">
            <el-form-item label="主题模式">
              <el-select v-model="settings.appearance.theme" style="width: 200px">
                <el-option label="跟随系统" value="system" />
                <el-option label="浅色" value="light" />
                <el-option label="深色" value="dark" />
              </el-select>
            </el-form-item>
            <el-form-item label="字体大小">
              <el-slider v-model="settings.appearance.fontSize" :min="12" :max="24" show-tooltip style="width: 240px" />
            </el-form-item>
          </el-form>
        </div>
      </div>
    </div>
    <div class="footer">
      <el-button @click="resetSettings">恢复默认</el-button>
      <el-button type="primary" @click="saveSettings">保存并关闭</el-button>
    </div>
  </div>
</template>

<style scoped>
.settings-window {
  width: 100%;
  height: 100%;
  background: var(--el-bg-color-overlay, #ffffff);
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
}

.header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 14px 20px;
  border-bottom: 1px solid var(--el-border-color-light, #e4e7ed);
}

.header h2 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  color: var(--el-text-color-primary, #303133);
}

.body {
  display: flex;
  flex: 1;
  overflow: hidden;
}

.sidebar {
  width: 160px;
  border-right: 1px solid var(--el-border-color-light, #e4e7ed);
  background: var(--el-fill-color-light, #f5f7fa);
}

.el-menu-vertical {
  height: 100%;
  border: none;
  background: transparent;
}

.content {
  flex: 1;
  padding: 20px;
  overflow-y: auto;
}

.tab-panel h3 {
  margin: 0 0 20px;
  font-size: 15px;
  font-weight: 600;
  color: var(--el-text-color-primary, #303133);
  padding-bottom: 8px;
  border-bottom: 1px solid var(--el-border-color-light, #e4e7ed);
}

.footer {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
  padding: 12px 20px;
  border-top: 1px solid var(--el-border-color-light, #e4e7ed);
  background: var(--el-fill-color-blank, #ffffff);
}
</style>
