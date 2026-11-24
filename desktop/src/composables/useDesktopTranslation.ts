/**
 * @file desktop/src/composables/useDesktopTranslation.ts
 * @description 桌面端翻译组合式 API - 复用共享层翻译逻辑，适配 Tauri 后端
 * @module desktop/composables
 * @boundary 仅供 desktop/src/ 使用
 */

import { ref, shallowRef, onUnmounted } from 'vue'
import type { TranslateRequest, TranslateResponse } from '../platform/desktop'
import { desktopApi } from '../platform/desktop'

interface TranslationState {
  sourceText: string
  targetText: string
  sourceLang: string
  targetLang: string
  isTranslating: boolean
  error: string | null
}

export function useDesktopTranslation() {
  const state = ref<TranslationState>({
    sourceText: '',
    targetText: '',
    sourceLang: 'auto',
    targetLang: 'zh-CN',
    isTranslating: false,
    error: null,
  })

  const history = shallowRef<Array<TranslateResponse & { timestamp: number }>>([])

  const translate = async (request?: Partial<TranslateRequest>) => {
    const payload: TranslateRequest = {
      text: request?.text ?? state.value.sourceText,
      from: request?.from ?? state.value.sourceLang,
      to: request?.to ?? state.value.targetLang,
      service: request?.service,
    }

    if (!payload.text.trim()) return

    state.value.isTranslating = true
    state.value.error = null

    try {
      const result = await desktopApi.translate(payload)
      state.value.targetText = result.text
      state.value.sourceText = payload.text
      state.value.sourceLang = result.from
      state.value.targetLang = result.to

      // 添加到历史记录
      history.value.unshift({
        ...result,
        timestamp: Date.now(),
      })
      // 限制历史记录数量
      if (history.value.length > 100) history.value.pop()

      return result
    } catch (error) {
      state.value.error = error instanceof Error ? error.message : '翻译失败'
      throw error
    } finally {
      state.value.isTranslating = false
    }
  }

  const swapLanguages = () => {
    if (state.value.sourceLang !== 'auto') {
      const temp = state.value.sourceLang
      state.value.sourceLang = state.value.targetLang
      state.value.targetLang = temp
    }
  }

  const clear = () => {
    state.value.sourceText = ''
    state.value.targetText = ''
    state.value.error = null
  }

  const copyResult = async () => {
    if (state.value.targetText) {
      await desktopApi.copyToClipboard(state.value.targetText)
    }
  }

  return {
    state,
    history,
    translate,
    swapLanguages,
    clear,
    copyResult,
  }
}

export function useGlobalHotkey() {
  const hotkeys = ref<Map<string, () => void>>(new Map())

  const register = async (hotkey: string, action: () => void) => {
    try {
      await desktopApi.registerGlobalHotkey({
        hotkey,
        action: 'show_floating', // 会在后端根据 hotkey 匹配具体动作
      })
      hotkeys.value.set(hotkey, action)
    } catch (error) {
      console.error(`Failed to register hotkey ${hotkey}:`, error)
      throw error
    }
  }

  const unregister = async (hotkey: string) => {
    try {
      await desktopApi.unregisterGlobalHotkey(hotkey)
      hotkeys.value.delete(hotkey)
    } catch (error) {
      console.error(`Failed to unregister hotkey ${hotkey}:`, error)
    }
  }

  onUnmounted(() => {
    hotkeys.value.forEach((_, hotkey) => {
      unregister(hotkey).catch(console.error)
    })
  })

  return { register, unregister, hotkeys }
}

export function useScreenCapture() {
  const captureRegion = async () => {
    return desktopApi.screenshot({ mode: 'region' })
  }

  const captureWindow = async (windowId?: number) => {
    return desktopApi.screenshot({ mode: 'window', windowId })
  }

  const captureScreen = async () => {
    return desktopApi.screenshot({ mode: 'screen' })
  }

  return { captureRegion, captureWindow, captureScreen }
}

export function useOcr() {
  const recognize = async (imageData: string, language?: string, engine?: 'tesseract' | 'paddleocr' | 'cloud') => {
    return desktopApi.ocr({ imageData, language, engine })
  }

  return { recognize }
}

export function useClipboard() {
  const copy = async (text: string) => {
    return desktopApi.copyToClipboard(text)
  }

  const paste = async () => {
    return desktopApi.readFromClipboard()
  }

  return { copy, paste }
}