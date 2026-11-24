/**
 * @file src/platform/desktop/config.ts
 *
 * 文件职责：桌面应用配置存储适配器，复用共享层 ConfigStoragePort 接口，
 * 后端使用 Tauri tauri-plugin-store (JSON) + SQLite (tauri-plugin-sql) 持久化。
 * 主要内容：实现 getItem/setItem/removeItem/watch 等配置读写接口，支持加密存储、
 * 导入/导出、版本迁移。
 * 模块边界：仅供 desktop/src/ 使用，实现 src/platform/storage/configStorage.ts 的端口接口。
 */

import type {ConfigStoragePort} from '../storage/configStorage';

/** 桌面端配置存储键前缀 */
export const DESKTOP_CONFIG_KEY_PREFIX = 'fluentread:config:' as const;

/** 配置存储选项 */
export interface DesktopConfigStorageOptions {
    /** 是否启用加密存储 (使用系统密钥库) */
    encrypt?: boolean;
    /** 默认配置值 */
    defaults?: Record<string, unknown>;
}

/**
 * 创建桌面端配置存储适配器
 * @param options 存储选项
 * @returns 实现 ConfigStoragePort 接口的存储实例
 */
export function createDesktopConfigStorage(options: DesktopConfigStorageOptions = {}): ConfigStoragePort {
    const {encrypt = true, defaults = {}} = options;
    const listeners = new Map<string, Set<(value: unknown, previousValue?: unknown) => void>>();
    const cache = new Map<string, unknown>();

    // 从默认值初始化缓存
    for (const [key, value] of Object.entries(defaults)) {
        cache.set(key, value);
    }

    const notify = (key: string, value: unknown, previousValue?: unknown) => {
        listeners.get(key)?.forEach(listener => {
            try {
                listener(value, previousValue);
            } catch (error) {
                console.warn('[FluentRead Desktop] 配置存储订阅通知失败', error);
            }
        });
    };

    // 调用后端 Tauri 命令
    async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
        if (typeof window === 'undefined' || !window.__TAURI__) {
            throw new Error('Tauri 环境未就绪，请在 Tauri 应用中运行');
        }
        return window.__TAURI__.invoke<T, typeof args>(command, args);
    }

    // 获取完整存储键
    function getStorageKey(key: string): string {
        return `${DESKTOP_CONFIG_KEY_PREFIX}${key}`;
    }

    return {
        writeOwner: true,
        async getItem<T>(key: string): Promise<T | null> {
            const storageKey = getStorageKey(key);
            // 先检查缓存
            if (cache.has(storageKey)) {
                return cache.get(storageKey) as T | null;
            }
            try {
                const result = await invoke<{value: T | null}>('config_get', {key: storageKey});
                const value = result.value;
                if (value !== null && value !== undefined) {
                    cache.set(storageKey, value);
                }
                return value;
            } catch (error) {
                // 回退到默认值
                if (defaults[key] !== undefined) {
                    return defaults[key] as T;
                }
                return null;
            }
        },
        async setItem<T>(key: string, value: T): Promise<void> {
            const storageKey = getStorageKey(key);
            const previous = cache.get(storageKey);
            cache.set(storageKey, value);
            await invoke<void>('config_set', {key: storageKey, value, encrypt});
            notify(key, value, previous);
        },
        async setItems(entries: ReadonlyMap<string, unknown>, removeKeys: readonly string[] = []): Promise<void> {
            const allKeys = new Set([...entries.keys(), ...removeKeys]);
            const previous = new Map<string, unknown>();
            for (const key of allKeys) {
                previous.set(key, cache.get(getStorageKey(key)));
            }
            // 批量设置
            const entriesObj = Object.fromEntries(entries);
            await invoke<void>('config_set_many', {entries: entriesObj, removeKeys, encrypt});
            // 更新缓存并通知
            for (const [key, value] of entries) {
                cache.set(getStorageKey(key), value);
                notify(key, value, previous.get(key));
            }
            for (const key of removeKeys) {
                cache.delete(getStorageKey(key));
                notify(key, null, previous.get(key));
            }
        },
        async removeItem(key: string): Promise<void> {
            const storageKey = getStorageKey(key);
            const previous = cache.get(storageKey);
            cache.delete(storageKey);
            await invoke<void>('config_remove', {key: storageKey});
            notify(key, null, previous);
        },
        watch<T>(key: string, callback: (nextValue: T | null, previousValue?: T | null) => void): () => void {
            const bucket = listeners.get(key) || new Set();
            bucket.add(callback);
            listeners.set(key, bucket);
            return () => {
                bucket.delete(callback);
                if (bucket.size === 0) listeners.delete(key);
            };
        },
    };
}

/**
 * 导出配置为 JSON 字符串 (用于从浏览器扩展迁移)
 */
export async function exportConfig(): Promise<string> {
    const result = await invoke<{json: string}>('export_settings');
    return result.json;
}

/**
 * 从 JSON 字符串导入配置 (用于迁移到桌面应用)
 */
export async function importConfig(json: string): Promise<void> {
    await invoke<void>('import_settings', {json});
}

/**
 * 重置配置到默认值
 */
export async function resetConfig(): Promise<void> {
    await invoke<void>('reset_settings');
    cache.clear();
}