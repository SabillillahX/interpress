/**
 * @file desktop/src/composables/useScreenCapture.ts
 * @description 屏幕捕获组合式 API - 区域选择、窗口捕获、全屏截图
 * @module desktop/composables
 * @boundary 仅供 desktop/src/ 使用
 */

import { ref, reactive, onUnmounted } from 'vue'
import { desktopApi, type ScreenshotResponse } from '../platform/desktop'

interface SelectionArea {
  x: number
  y: number
  width: number
  height: number
}

interface UseScreenCaptureOptions {
  onCapture?: (result: ScreenshotResponse) => void
  onCancel?: () => void
}

export function useScreenCapture(options: UseScreenCaptureOptions = {}) {
  const isSelecting = ref(false)
  const selection = reactive<SelectionArea>({ x: 0, y: 0, width: 0, height: 0 })
  const overlayRef = ref<HTMLDivElement | null>(null)
  const startPoint = ref<{ x: number; y: number } | null>(null)

  const startRegionSelection = () => {
    isSelecting.value = true
    createOverlay()
  }

  const cancelSelection = () => {
    isSelecting.value = false
    removeOverlay()
    selection.x = selection.y = selection.width = selection.height = 0
    options.onCancel?.()
  }

  const createOverlay = () => {
    if (overlayRef.value) return

    const overlay = document.createElement('div')
    overlay.style.cssText = `
      position: fixed;
      top: 0; left: 0;
      width: 100vw; height: 100vh;
      background: rgba(0, 0, 0, 0.3);
      z-index: 999998;
      cursor: crosshair;
    `
    overlay.addEventListener('mousedown', onMouseDown)
    overlay.addEventListener('mousemove', onMouseMove)
    overlay.addEventListener('mouseup', onMouseUp)
    overlay.addEventListener('keydown', onKeyDown)

    document.body.appendChild(overlay)
    overlayRef.value = overlay

    // 请求焦点以接收键盘事件
    overlay.focus()
  }

  const removeOverlay = () => {
    if (overlayRef.value) {
      overlayRef.value.removeEventListener('mousedown', onMouseDown)
      overlayRef.value.removeEventListener('mousemove', onMouseMove)
      overlayRef.value.removeEventListener('mouseup', onMouseUp)
      overlayRef.value.removeEventListener('keydown', onKeyDown)
      overlayRef.value.remove()
      overlayRef.value = null
    }
  }

  const onMouseDown = (e: MouseEvent) => {
    startPoint.value = { x: e.clientX, y: e.clientY }
    selection.x = e.clientX
    selection.y = e.clientY
    selection.width = 0
    selection.height = 0
    updateSelectionVisual()
  }

  const onMouseMove = (e: MouseEvent) => {
    if (!startPoint.value) return

    const x = Math.min(startPoint.value.x, e.clientX)
    const y = Math.min(startPoint.value.y, e.clientY)
    const width = Math.abs(e.clientX - startPoint.value.x)
    const height = Math.abs(e.clientY - startPoint.value.y)

    selection.x = x
    selection.y = y
    selection.width = width
    selection.height = height

    updateSelectionVisual()
  }

  const onMouseUp = async () => {
    if (!startPoint.value || selection.width < 10 || selection.height < 10) {
      cancelSelection()
      return
    }

    removeOverlay()
    isSelecting.value = false

    try {
      // 调用后端截图 API，传入选区坐标
      const result = await desktopApi.screenshot({
        mode: 'region',
        // 注意：后端需要根据坐标截取对应区域
      })
      options.onCapture?.(result)
    } catch (error) {
      console.error('Screen capture failed:', error)
    }

    startPoint.value = null
  }

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      cancelSelection()
    }
  }

  const updateSelectionVisual = () => {
    if (!overlayRef.value) return

    // 移除旧的选择框
    const oldSelection = overlayRef.value.querySelector('.selection-box')
    if (oldSelection) oldSelection.remove()

    if (selection.width > 0 && selection.height > 0) {
      const box = document.createElement('div')
      box.className = 'selection-box'
      box.style.cssText = `
        position: absolute;
        left: ${selection.x}px;
        top: ${selection.y}px;
        width: ${selection.width}px;
        height: ${selection.height}px;
        border: 2px solid #409eff;
        background: rgba(64, 158, 255, 0.1);
        box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.3);
        pointer-events: none;
      `
      overlayRef.value.appendChild(box)

      // 显示尺寸提示
      const label = document.createElement('div')
      label.style.cssText = `
        position: absolute;
        left: ${selection.x}px;
        top: ${Math.max(selection.y - 24, 0)}px;
        background: #409eff;
        color: white;
        padding: 2px 8px;
        border-radius: 4px;
        font-size: 12px;
        white-space: nowrap;
        pointer-events: none;
      `
      label.textContent = `${selection.width} × ${selection.height}`
      box.appendChild(label)
    }
  }

  /** 截取全屏 */
  const captureScreen = async () => {
    try {
      const result = await desktopApi.screenshot({ mode: 'screen' })
      options.onCapture?.(result)
      return result
    } catch (error) {
      console.error('Full screen capture failed:', error)
      throw error
    }
  }

  /** 截取指定窗口 */
  const captureWindow = async (windowId: number) => {
    try {
      const result = await desktopApi.screenshot({ mode: 'window', windowId })
      options.onCapture?.(result)
      return result
    } catch (error) {
      console.error('Window capture failed:', error)
      throw error
    }
  }

  onUnmounted(() => {
    removeOverlay()
  })

  return {
    isSelecting,
    selection,
    startRegionSelection,
    cancelSelection,
    captureScreen,
    captureWindow,
  }
}

/** 选区截图工具栏组件建议结构（供参考）
 *
 * <template>
 *   <div class="screenshot-toolbar" v-if="isSelecting">
 *     <el-button @click="confirmCapture" type="primary">确认</el-button>
 *     <el-button @click="cancelSelection">取消</el-button>
 *     <el-button @click="recapture">重选</el-button>
 *   </div>
 * </template>
 */