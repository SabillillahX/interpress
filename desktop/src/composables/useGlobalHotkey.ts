/**
 * @file desktop/src/composables/useGlobalHotkey.ts
 * @description 全局热键管理组合式 API
 * @module desktop/composables
 * @boundary 仅供 desktop/src/ 使用
 */

import { ref, onUnmounted } from 'vue'
import { desktopApi } from '../platform/desktop'

export interface HotkeyAction {
  hotkey: string
  description: string
  handler: () => void
}

export function useGlobalHotkey() {
  const registeredHotkeys = ref<Set<string>>(new Set())
  const hotkeyActions = ref<Map<string, HotkeyAction>>(new Map())

  /** 注册热键 */
  const register = async (action: HotkeyAction) => {
    if (registeredHotkeys.value.has(action.hotkey)) {
      console.warn(`Hotkey ${action.hotkey} already registered`)
      return
    }

    try {
      await desktopApi.registerGlobalHotkey({
        hotkey: action.hotkey,
        action: 'show_floating', // 后端根据热键字符串分发
      })
      registeredHotkeys.value.add(action.hotkey)
      hotkeyActions.value.set(action.hotkey, action)
    } catch (error) {
      console.error(`Failed to register hotkey ${action.hotkey}:`, error)
      throw error
    }
  }

  /** 注销热键 */
  const unregister = async (hotkey: string) => {
    if (!registeredHotkeys.value.has(hotkey)) return

    try {
      await desktopApi.unregisterGlobalHotkey(hotkey)
      registeredHotkeys.value.delete(hotkey)
      hotkeyActions.value.delete(hotkey)
    } catch (error) {
      console.error(`Failed to unregister hotkey ${hotkey}:`, error)
    }
  }

  /** 注销所有热键 */
  const unregisterAll = async () => {
    for (const hotkey of registeredHotkeys.value) {
      await unregister(hotkey)
    }
  }

  /** 获取已注册热键列表 */
  const getRegistered = () => Array.from(hotkeyActions.value.values())

  /** 检查热键是否已注册 */
  const isRegistered = (hotkey: string) => registeredHotkeys.value.has(hotkey)

  onUnmounted(() => {
    unregisterAll().catch(console.error)
  })

  return {
    register,
    unregister,
    unregisterAll,
    getRegistered,
    isRegistered,
    registeredHotkeys,
  }
}

/** 预设热键配置 */
export const DEFAULT_HOTKEYS: Omit<HotkeyAction, 'handler'>[] = [
  { hotkey: 'Ctrl+Shift+T', description: '显示/隐藏悬浮翻译窗口' },
  { hotkey: 'Ctrl+Shift+S', description: '截图 OCR 翻译' },
  { hotkey: 'Ctrl+Shift+V', description: '剪贴板翻译' },
  { hotkey: 'Ctrl+Shift+W', description: '划词翻译模式' },
]