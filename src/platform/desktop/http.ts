/**
 * @file src/platform/desktop/http.ts
 *
 * 文件职责：桌面应用 HTTP 客户端适配器，复用共享层 RuntimeFetch 接口，
 * 后端使用 Rust reqwest 客户端发起网络请求。
 * 主要内容：实现 RuntimeFetch、RuntimeFetchPolicy、RuntimeAbortContext 等类型和函数，
 * 支持超时控制、取消信号、错误处理。
 * 模块边界：仅供 desktop/src/ 使用，实现 src/platform/http/runtime.ts 的端口接口。
 */

import type {RuntimeFetch, RuntimeFetchPolicy, RuntimeAbortContext} from '../../platform/http/runtime';

/** 桌面端 HTTP 请求选项 */
export interface DesktopHttpOptions {
    /** 请求超时毫秒 */
    timeoutMs?: number;
    /** 是否跟随重定向 */
    followRedirects?: boolean;
    /** 最大重定向次数 */
    maxRedirects?: number;
    /** 用户代理 */
    userAgent?: string;
    /** 默认请求头 */
    defaultHeaders?: Record<string, string>;
}

/** 内部状态 */
let activeFetch: RuntimeFetch | null = null;
let defaultOptions: DesktopHttpOptions = {
    timeoutMs: 30000,
    followRedirects: true,
    maxRedirects: 10,
    userAgent: 'FluentRead Desktop/1.0',
    defaultHeaders: {
        'Accept': 'application/json, text/plain, */*',
        'Content-Type': 'application/json',
    },
};

/**
 * 创建运行时中止上下文 (合并调用方 signal 与本地超时)
 */
export function createRuntimeAbortContext(
    timeoutMs: number,
    callerSignal?: AbortSignal,
): RuntimeAbortContext {
    const controller = new AbortController();
    let timedOut = false;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const cleanup = () => {
        clearTimeout(timer);
        callerSignal?.removeEventListener('abort', onCallerAbort);
    };

    const onCallerAbort = () => {
        cleanup();
        controller.abort(callerSignal?.reason);
    };

    if (callerSignal?.aborted) {
        onCallerAbort();
    } else {
        callerSignal?.addEventListener('abort', onCallerAbort, {once: true});
        timer = setTimeout(() => {
            cleanup();
            timedOut = true;
            controller.abort();
        }, timeoutMs);
    }

    return {
        signal: controller.signal,
        didTimeout: () => timedOut,
        cleanup,
    };
}

/**
 * 从 AbortSignal 保留 Error 类型的取消原因
 */
export function abortErrorFromSignal(signal?: AbortSignal): Error {
    return signal?.reason instanceof Error
        ? signal.reason
        : new DOMException('The request was aborted.', 'AbortError');
}

/**
 * 设置运行时 HTTP transport
 * @param nextFetch 自定义 fetch 实现 (用于测试或特殊环境)
 */
export function setRuntimeFetch(nextFetch?: RuntimeFetch): void {
    activeFetch = nextFetch || null;
}

/**
 * 配置默认 HTTP 选项
 */
export function configureHttp(options: Partial<DesktopHttpOptions>): void {
    defaultOptions = {...defaultOptions, ...options};
}

/**
 * 获取当前 HTTP 客户端
 * 始终通过当前端口发起请求，默认委托给后端 reqwest
 */
export function getRuntimeFetch(): RuntimeFetch {
    if (activeFetch) return activeFetch;

    return async (input: RequestInfo | URL, init?: RequestInit, policy?: RuntimeFetchPolicy): Promise<Response> => {
        const url = input instanceof Request ? input.url : input.toString();
        const method = (input instanceof Request ? input.method : init?.method) || 'GET';
        const headers: Record<string, string> = {...defaultOptions.defaultHeaders};

        // 合并请求头
        if (init?.headers) {
            if (init.headers instanceof Headers) {
                init.headers.forEach((value, key) => {
                    headers[key] = value;
                });
            } else if (Array.isArray(init.headers)) {
                for (const [key, value] of init.headers) {
                    headers[key] = value;
                }
            } else {
                Object.assign(headers, init.headers);
            }
        }

        // 准备请求体
        let body: string | undefined;
        if (init?.body) {
            if (typeof init.body === 'string') {
                body = init.body;
            } else if (init.body instanceof FormData) {
                // FormData 需要特殊处理，这里简化为 JSON
                const formData: Record<string, string> = {};
                for (const [key, value] of init.body.entries()) {
                    formData[key] = value.toString();
                }
                body = JSON.stringify(formData);
                headers['Content-Type'] = 'application/x-www-form-urlencoded';
            } else if (init.body instanceof URLSearchParams) {
                body = init.body.toString();
                headers['Content-Type'] = 'application/x-www-form-urlencoded';
            } else {
                body = JSON.stringify(init.body);
            }
        }

        // 调用后端 Tauri 命令
        if (typeof window === 'undefined' || !window.__TAURI__) {
            throw new Error('Tauri 环境未就绪，请在 Tauri 应用中运行');
        }

        const timeoutMs = defaultOptions.timeoutMs || 30000;
        const abortContext = createRuntimeAbortContext(timeoutMs, init?.signal);

        try {
            const result = await window.__TAURI__.invoke<{
                status: number;
                statusText: string;
                headers: Record<string, string>;
                body: string;
                url: string;
            }>('http_request', {
                url,
                method,
                headers,
                body,
                timeoutMs,
                followRedirects: defaultOptions.followRedirects,
                maxRedirects: defaultOptions.maxRedirects,
            });

            // 构造 Response 对象
            const responseHeaders = new Headers();
            for (const [key, value] of Object.entries(result.headers)) {
                responseHeaders.append(key, value);
            }

            // 处理错误响应体限制
            let responseBody = result.body;
            if (policy?.errorBodyLimit && responseBody.length > policy.errorBodyLimit.maxBytes) {
                responseBody = policy.errorBodyLimit.replacement;
            }

            const response = new Response(responseBody, {
                status: result.status,
                statusText: result.statusText,
                headers: responseHeaders,
            });

            // 模拟 Response.url
            Object.defineProperty(response, 'url', {value: result.url, writable: false});

            return response;
        } catch (error) {
            abortContext.cleanup();
            if (error instanceof Error) {
                // 检查是否为取消错误
                if (error.name === 'AbortError' || error.message.includes('abort')) {
                    throw abortErrorFromSignal(abortContext.signal);
                }
                throw error;
            }
            throw new Error(`HTTP 请求失败: ${String(error)}`);
        } finally {
            abortContext.cleanup();
        }
    };
}

/**
 * 终止已放弃响应的未读正文
 */
export function cancelUnreadResponseBody(response: Partial<Pick<Response, 'body' | 'bodyUsed'>>): void {
    if (response.bodyUsed) return;
    try {
        void response.body?.cancel().catch(() => undefined);
    } catch {
        // 兼容同步抛错的 transport，保留调用方的原始结果
    }
}

/**
 * 读取失败或超限时发起取消并释放锁
 */
export function cancelResponseReader(reader: Pick<ReadableStreamDefaultReader, 'cancel' | 'releaseLock'>): void {
    try {
        void reader.cancel().catch(() => undefined);
    } catch {
        // 自定义 transport 也可能同步抛错
    } finally {
        try {
            reader.releaseLock();
        } catch {
            // reader 的自定义锁清理也不能覆盖原始错误
        }
    }
}

/**
 * 创建带有默认配置的 HTTP 客户端
 * 供 provider adapter 直接使用
 */
export function createDesktopHttpClient(options: DesktopHttpOptions = {}): RuntimeFetch {
    const mergedOptions = {...defaultOptions, ...options};
    const previousOptions = {...defaultOptions};
    configureHttp(mergedOptions);
    const fetch = getRuntimeFetch();
    // 恢复之前的配置 (可选，视使用场景而定)
    // configureHttp(previousOptions);
    return fetch;
}