/**
 * @file desktop/src/platform/desktop.ts
 * @description 桌面应用平台适配层 - 封装 Tauri invoke 调用，提供类型安全的 API
 * @module desktop/platform
 * @boundary 仅供 desktop/src/ 使用，不得被 src/ 共享层导入
 */

import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen, emit as tauriEmit } from '@tauri-apps/api/event'

// Tauri 类型声明
declare global {
  interface Window {
    __TAURI__: {
      invoke: <T, Args = unknown>(command: string, args?: Args) => Promise<T>
      convertFileSrc: (filePath: string) => string
      event: {
        listen: <T>(event: string, handler: (event: { payload: T }) => void) => Promise<() => void>
        emit: (event: string, payload?: unknown) => Promise<void>
      }
    }
    __TAURI_INTERNALS__: unknown
  }
}

/** 翻译请求参数 */
export interface TranslateRequest {
  text: string
  from: string
  to: string
  service?: string
}

/** 翻译响应 */
export interface TranslateResponse {
  text: string
  from: string
  to: string
  service: string
}

/** OCR 请求参数 */
export interface OcrRequest {
  imageData: string // base64 encoded
  language?: string
  engine?: 'tesseract' | 'paddleocr' | 'cloud'
}

/** OCR 响应 */
export interface OcrResponse {
  text: string
  blocks: OcrBlock[]
  language: string
}

export interface OcrBlock {
  text: string
  bbox: { x: number; y: number; width: number; height: number }
  confidence: number
}

/** 截图请求参数 */
export interface ScreenshotRequest {
  mode: 'region' | 'window' | 'screen'
  windowId?: number
  region?: { x: number; y: number; width: number; height: number }
}

/** 选择区域类型 */
export interface SelectionRegion {
  x: number
  y: number
  width: number
  height: number
}

/** 截图响应 */
export interface ScreenshotResponse {
  success: boolean
  data?: string // base64 encoded
  width?: number
  height?: number
  error?: string
}

/** 文本提取请求参数 */
export interface ExtractTextRequest {
  strategy?: 'auto' | 'atspi' | 'clipboard' | 'ocr'
}

/** 文本提取响应 */
export interface ExtractTextResponse {
  text: string
  source: string
  language?: string
  success: boolean
  error?: string
}

/** 文本提取响应 */
export interface ExtractTextResponse {
  text: string
  source: string
  language?: string
  success: boolean
  error?: string
}

/** OCR 从图片请求参数 */
export interface OcrFromImageRequest {
  image_base64: string
  language?: string
}

/** OCR 从图片响应 */
export interface OcrFromImageResponse {
  text: string
  language: string
  success: boolean
  error?: string
}

/** 设置结构 */
export interface AppSettings {
  general: {
    startAtLogin: boolean
    showInTray: boolean
    globalHotkey: string
  }
  translation: {
    defaultSourceLang: string
    defaultTargetLang: string
    preferredService: string
  }
  ocr: {
    engine: 'tesseract' | 'paddleocr' | 'cloud'
    language: string
  }
  appearance: {
    theme: 'system' | 'light' | 'dark'
    fontSize: number
  }
}

/** 热键注册参数 */
export interface RegisterHotkeyRequest {
  hotkey: string
  action: 'show_floating' | 'translate_selection' | 'screenshot_ocr'
}

/** 平台能力检查结果 */
export interface PlatformCapabilities {
  globalShortcuts: boolean
  systemTray: boolean
  screenshot: boolean
  clipboard: boolean
  accessibility: boolean
  wayland: boolean
}

/**
 * 安全调用 Tauri 命令
 * @param command 命令名称
 * @param args 参数
 * @returns Promise 解析为命令结果
 * @throws 如果 Tauri 未就绪或命令执行失败
 */
async function invoke<T, Args = Record<string, unknown>>(command: string, args?: Args): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args as any)
  } catch (error) {
    console.error(`Tauri invoke "${command}" failed:`, error)
    throw error
  }
}

/**
 * 翻译文本
 */
export async function translate(request: TranslateRequest): Promise<TranslateResponse> {
  return invoke<TranslateResponse>('translate', { request })
}

/**
 * OCR 识别图片
 */
export async function ocr(request: OcrRequest): Promise<OcrResponse> {
  return invoke<OcrResponse>('ocr_recognize', { request })
}

/**
 * 截图
 */
export async function screenshot(request: ScreenshotRequest): Promise<ScreenshotResponse> {
  return invoke<ScreenshotResponse>('screenshot', { request })
}

/**
 * 获取设置
 */
export async function getSettings(): Promise<AppSettings> {
  return invoke<AppSettings>('get_settings')
}

/**
 * 保存设置
 */
export async function saveSettings(settings: AppSettings): Promise<void> {
  return invoke<void>('save_settings', { settings })
}

/**
 * 注册全局热键
 */
export async function registerGlobalHotkey(request: RegisterHotkeyRequest): Promise<void> {
  return invoke<void>('register_global_hotkey', { request })
}

/**
 * 注销全局热键
 */
export async function unregisterGlobalHotkey(hotkey: string): Promise<void> {
  return invoke<void>('unregister_global_hotkey', { hotkey })
}

/**
 * 显示/隐藏悬浮窗
 */
export async function toggleFloatingWindow(show?: boolean): Promise<void> {
  return invoke<void>('toggle_floating_window', { show })
}

/**
 * 获取平台能力
 */
export async function getPlatformCapabilities(): Promise<PlatformCapabilities> {
  return invoke<PlatformCapabilities>('get_platform_capabilities')
}

/**
 * 退出应用
 */
export async function quitApp(): Promise<void> {
  return invoke<void>('app_quit')
}

/**
 * 显示/隐藏设置窗口
 */
export async function toggleSettingsWindow(show?: boolean): Promise<void> {
  return invoke<void>('toggle_settings_window', { show })
}

/**
 * 复制文本到剪贴板
 */
export async function copyToClipboard(text: string): Promise<void> {
  return invoke<void>('copy_to_clipboard', { text })
}

/**
 * 从剪贴板读取文本
 */
export async function readFromClipboard(): Promise<string> {
  return invoke<string>('read_from_clipboard')
}

/**
 * 提取文本（通过 AT-SPI、剪贴板模拟或 OCR）
 */
export async function extractText(request: ExtractTextRequest): Promise<ExtractTextResponse> {
  return invoke<ExtractTextResponse>('extract_text', { request })
}

/**
 * 从图片进行 OCR 识别
 */
export async function ocrFromImage(request: OcrFromImageRequest): Promise<OcrFromImageResponse> {
  return invoke<OcrFromImageResponse>('ocr_from_image', { request })
}

/**
 * 保存图片到文件
 */
export async function saveImage(base64Data: string): Promise<void> {
  return invoke<void>('save_image', { base64Data })
}

/**
 * 截图（支持区域、窗口、全屏）
 */
export async function captureScreenshot(request: ScreenshotRequest): Promise<ScreenshotResponse> {
  return invoke<ScreenshotResponse>('screenshot', { request })
}

/**
 * 监听 Tauri 事件
 */
export async function listen<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  return tauriListen<T>(event, (e) => handler(e.payload))
}

/**
 * 发送 Tauri 事件
 */
export async function emit(event: string, payload?: unknown): Promise<void> {
  return tauriEmit(event, payload)
}

/** 导出所有 API 的聚合对象，便于组合式 API 使用 */
export const desktopApi = {
  translate,
  ocr,
  screenshot,
  captureScreenshot,
  getSettings,
  saveSettings,
  registerGlobalHotkey,
  unregisterGlobalHotkey,
  toggleFloatingWindow,
  getPlatformCapabilities,
  quitApp,
  toggleSettingsWindow,
  copyToClipboard,
  readFromClipboard,
  extractText,
  ocrFromImage,
  listen,
  emit,
}