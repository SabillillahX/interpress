# FluentRead 开发规则

## 项目定位

- **FluentRead** 是主要开发目标：一款提供全文双语翻译、划词翻译和多翻译服务支持的浏览器扩展。
- **FluentRead Desktop (Ubuntu)** 是新增目标：一款在 Ubuntu 桌面原生运行、可在任意应用窗口上层进行划词/全文翻译的桌面应用。
- 上级工作区仅用于参考。需求未指名其他项目时，一律在本项目实现。

## 技术基线

### 浏览器扩展 (现有)
- 保持现有技术栈：WXT 0.21、Vue 3、TypeScript、Element Plus 和 pnpm 12。当前锁文件实际使用 WXT 0.21.5。未经明确升级任务，不按新版文档擅自使用仅在更高版本存在的 API。
- 遵循 [架构设计](docs/architecture.md) 的单向模块边界：
  - `entrypoints/`：WXT 文件式入口，只绑定生命周期并组装 `src/app`。
  - `src/app/`：background/content/popup/options/document/offscreen 的静态 composition root；`userscript/` 是独立发布出口。
  - `src/features/`：全文、悬浮、划词、输入框、词书、图片、区域、文档和视频等纵向业务。
  - `src/core/`：翻译候选、快捷键、OCR 等无浏览器副作用的纯算法。
  - `src/services/`：翻译、缓存、配置等跨 feature 编排。
  - `src/providers/` 与 `src/platform/`：供应商适配和浏览器/存储/HTTP/offscreen 边界。
  - `src/shared/` 与 `src/ui/`：无业务语义的小型工具和复用 UI/token。
- 已删除旧 `entrypoints/utils/` 兼容层；生产代码和测试必须直接使用 `src` 公共路径，不得重新创建入口工具目录或兼容壳。
- 新功能应复用现有配置、消息、翻译服务和挂载机制，避免另建一套并行状态或通信体系。
- 内容脚本运行在任意网页中。新增 DOM、样式和事件时使用 FluentRead 专属命名，避免污染宿主页面；卸载、关闭或页面离开时清理监听器、计时器、观察器、挂载节点和未完成请求。
- 浏览器 API 优先使用项目现有的 `browser`/webextension-polyfill 方式，并同时考虑 Chrome、Edge 和 Firefox 的行为差异。
- API 密钥、令牌和用户配置只能按现有本地存储方案处理，不写入日志、源码、测试夹具或提交内容。

### Ubuntu 桌面应用 (新增)
- **技术栈**：Tauri 2.x + Rust + Vue 3 + TypeScript + Element Plus，复用现有 `src/core/`、`src/services/`、`src/providers/`、`src/shared/`、`src/ui/` 纯逻辑层。
- **架构分层**：
  - `desktop/` (新增顶层目录)：Tauri 应用入口、Rust 后端、系统集成层
    - `desktop/src-tauri/`：Rust 后端代码（系统托盘、全局热键、窗口管理、剪贴板、屏幕捕获、OCR 调用、Wayland/X11 适配）
    - `desktop/src/`：前端 Vue 代码（悬浮翻译窗口、设置界面、词书、历史记录）
  - 复用层：`src/core/` (纯算法)、`src/services/` (翻译编排)、`src/providers/` (翻译供应商)、`src/shared/` (工具函数)、`src/ui/` (Vue 组件与设计 token)
  - 平台抽象层：`src/platform/desktop/` (新增) 对应浏览器端的 `src/platform/browser/`、`src/platform/storage/` 等
- **系统集成能力**：
  - 全局热键注册（如 `Ctrl+Shift+T` 触发划词翻译）
  - 系统托盘常驻、右键菜单
  - 无边框、置顶、穿透点击的悬浮翻译窗口（类似现有 `floating-ball` feature）
  - 屏幕区域截图 + OCR（复用现有 `image-translation` / `area-translation` 核心逻辑，接入 Tesseract/PaddleOCR）
  - 剪贴板监听与写入（划词即译、翻译结果复制）
  - Wayland (GNOME/KDE) 与 X11 双协议支持，使用 `wlr-layer-shell` / `xdg-foreign` / `screencopy` 等协议
  - 应用间文本提取：Accessibility (AT-SPI) / 选区监听 / 剪贴板轮询
- **配置与数据存储**：
  - 复用 `src/services/config` 核心逻辑，后端改用 Tauri `tauri-plugin-store` / `tauri-plugin-sql` (SQLite) / 文件系统
  - 翻译缓存复用 `src/services/translation/cache`，后端用 SQLite / IndexedDB 兼容层
  - 统一配置迁移协议，支持从浏览器扩展导入/导出配置
- **构建与分发**：
  - `pnpm build:desktop` 构建 `.deb` / `.AppImage` / `.tar.gz`
  - GitHub Actions 矩阵构建 (ubuntu-latest, ubuntu-22.04, ubuntu-24.04)
  - 自动更新通过 Tauri updater (GitHub Releases)

## WXT 官方依据

- WXT 是 FluentRead 浏览器扩展的开发框架。涉及入口、manifest、构建、浏览器目标、内容脚本、后台脚本、扩展 UI、存储、消息通信或 WXT 配置时，优先查阅官方资料：
  - 官网与文档：<https://wxt.dev/>
  - WXT API 参考：<https://wxt.dev/api/reference/wxt/>
  - 官方示例：<https://wxt.dev/examples.html>
  - 安装与入门指南：<https://wxt.dev/guide/installation.html>
  - 官方源码：<https://github.com/wxt-dev/wxt>
- 官方文档和源码是 WXT 行为的权威依据；参考项目、博客、搜索结果和既有印象只能作为补充。
- 使用官方文档前先核对 FluentRead 锁定的 WXT 版本。若当前文档描述的是更高版本，应查对应版本的源码、类型定义或变更记录，不能假设 API 向下兼容。
- 遵循 WXT 的文件式入口和构建约定，优先使用 WXT 提供的 `defineBackground`、`defineContentScript`、配置、manifest 与跨浏览器构建能力，不重复搭建框架已经提供的基础设施。
- 新增入口或浏览器能力时，同时检查生成的 manifest、所需权限、Chrome/Edge/Firefox 差异，以及 MV2/MV3 生命周期差异。

## Tauri 官方依据 (桌面应用新增)

- Tauri 是 FluentRead Desktop 的桌面应用框架。涉及 Rust 后端、前端绑定、窗口管理、系统托盘、全局热键、剪贴板、文件系统、SQLite、自动更新、侧载、代签时，优先查阅官方资料：
  - 官网与文档：<https://tauri.app/>
  - Tauri 2.x API 参考：<https://tauri.app/v2/api/>
  - 官方示例：<https://tauri.app/v2/examples/>
  - Rust crate 文档：`tauri`, `tauri-plugin-global-shortcut`, `tauri-plugin-clipboard-manager`, `tauri-plugin-store`, `tauri-plugin-sql`, `tauri-plugin-updater`, `tauri-plugin-single-instance`, `tauri-plugin-positioner`
  - Wayland 协议集成参考：<https://wayland.freedesktop.org/>、<https://github.com/tauri-apps/tauri/discussions/categories/wayland>
- 官方文档和源码是 Tauri 行为的权威依据；参考项目、博客、搜索结果和既有印象只能作为补充。
- 遵循 Tauri 的安全模型：前端只通过 `invoke` 调用后端命令，后端命令需显式注册并校验权限；`capability` 机制最小化权限。
- 新增系统能力时，同时检查生成的 `tauri.conf.json`、`Cargo.toml` 依赖、Linux `.desktop` 文件、AppImage/DEB 元数据，以及 Wayland/X11 差异。

## 实现原则

- `src/` 下每个 TypeScript、Vue、CSS 与 Markdown 文件必须从第一个字符开始书写中文长注释，明确 `@file` 路径、文件职责、主要内容和模块边界；职责变化时同步更新，不得复制空泛模板。
- `desktop/` 下每个 Rust、TypeScript、Vue、CSS 与 Markdown 文件同理必须书写中文长注释。
- 修复问题时处理根因，并覆盖翻译、恢复原文、重复触发、动态 DOM、页面卸载和失败重试等相关状态。
- 引入新的翻译服务时放入 `src/providers/translation/`，通过 provider registry 与 `src/services/translation` 接入；补齐配置可见性、错误处理和调用路径，不在 UI 组件中直接散落网络请求。
- 从参考项目借鉴功能时，将概念适配为 Vue/TypeScript/Rust 实现；不要引入 React 专用依赖或跨仓库运行时耦合。
- **复用优先**：桌面应用必须最大化复用 `src/core/`、`src/services/`、`src/providers/`、`src/shared/`、`src/ui/` 的现有代码。仅在 `desktop/src-tauri/` 编写系统集成层，`desktop/src/` 编写桌面专用 UI 组件。
- 控制改动范围，不顺手重写无关代码；除非任务需要，不升级依赖或改变构建工具。
- 搜索限定当前任务 checkout 的相关子目录；文档先定位标题再读片段，避免重复读取其他 worktree、历史报告和构建产物。
- 用户可见行为变化同步更新相关文档；版本号和发布产物仅在用户明确要求发布时修改。

## 验证

### 浏览器扩展 (现有)
- 测试分组、覆盖率定义和一键回归以 [测试与回归](docs/testing.md) 为准。
- 测试文档入口按专题指向详细案例，只读取相关部分。分组命令接受文件/目录和 `-t` 筛选，先用 `--dry-run` 核对范围；未知参数或零匹配须失败，不能静默扩大测试。
- 完整测试/构建日志写入证据目录，终端只返回摘要、相关失败及路径；原始诊断、错误/告警门禁和退出码保持可核对。
- 测试与回归须检查 FluentRead 自身的运行时错误和告警，覆盖本次相关的内容脚本隔离世界、扩展页面与后台；在导航/加载前开始采集，重载后继续采集新后台。发现错误或告警须定位、修复并重跑相关用例，不能仅凭功能断言或构建成功判为通过。诊断归属、负向用例预期和采集缺口按 `docs/testing.md` 的门禁记录，禁止宽泛忽略、吞异常或删除日志掩盖问题。
- 使用 `pnpm test:audit` 检查测试唯一归类、重复用例、`.only`、无说明 `.skip` 和覆盖率忽略。
- 按改动选择 `pnpm test:architecture`、`pnpm test:unit`、`pnpm test:functional`、`pnpm test:regression`。
- 迁入 `src` 的可执行业务模块使用 `pnpm test:coverage`，statements/branches/functions/lines 四维均须 100%。
- 使用 `pnpm compile` 做 TypeScript/Vue 类型检查。
- 涉及扩展构建或入口行为时同时运行 `pnpm build` 与 `pnpm build:firefox`；共享翻译或平台代码还要运行 `pnpm build:userscript` 和 userscript verifier。
- 涉及文档时运行 `pnpm docs:build`。
- `pnpm test:regression:all` 执行确定性的一键回归。真实浏览器层必须显式开启，使用临时 profile、第二屏可见但不抢焦点的正常尺寸窗口和 focus-safe helper；不得连接用户日常 profile、最小化窗口或调用 `bringToFront()`。
- 自动化按键名称使用标准 `Control`，不要使用 `CTRL`；浏览器报告必须说明 launch mode、focus policy、window placement、执行范围与证据目录。
- 不把参考项目自身的测试通过视为 FluentRead 的验证结果。

### Ubuntu 桌面应用 (新增)
- **单元测试**：Rust 后端 `cargo test`，前端复用 `pnpm test:unit` (Vitest)；核心纯逻辑复用现有覆盖率门禁 (100% 四维)。
- **集成测试**：
  - `pnpm test:desktop:unit` - 前端单测 (包含桌面专用组件)
  - `pnpm test:desktop:integration` - Tauri 命令调用、IPC、状态管理测试 (使用 `tauri-testing` / `webdriverio` + 真实 Tauri 进程)
  - `pnpm test:desktop:e2e` - 真实桌面环境端到端测试 (Playwright + 虚拟显示器 Xvfb/Wayland，测试全局热键、悬浮窗、截图 OCR、剪贴板、托盘菜单)
- **构建验证**：
  - `pnpm build:desktop` - 生成 `.deb` `.AppImage` `.tar.gz`
  - `pnpm test:desktop:install` - 在干净 Ubuntu VM/容器中安装 `.deb`，验证启动、托盘、热键、权限请求
  - `pnpm test:desktop:wayland` / `pnpm test:desktop:x11` - 双协议回归
- **代码质量**：
  - `cargo clippy -- -D warnings` - Rust 静态检查
  - `cargo fmt --check` - Rust 格式检查
  - `pnpm compile` - TypeScript/Vue 类型检查 (含桌面前端)
- **架构约束测试**：
  - 现有 `pnpm test:architecture` 扩展检查桌面端依赖方向
  - 桌面前端不得直接 import `desktop/src-tauri/` 内部实现，只通过 `invoke` / 类型定义
  - Rust 后端不得直接 import 前端代码
  - 共享层 `src/` 不得 import `desktop/` 或 `entrypoints/`
- **性能基准**：
  - 启动时间 < 2s (冷启动)、< 500ms (热启动)
  - 悬浮窗显示延迟 < 100ms
  - 截图+OCR 延迟 < 2s (本地模型)
  - 内存占用 < 150MB (常驻托盘)、< 300MB (活跃翻译)
- **一键回归**：`pnpm test:regression:all -- --desktop` 追加桌面端全流水线

## 目录结构总览 (更新)

```text
FluentRead/
├── entrypoints/                    # WXT 浏览器扩展入口
├── src/                            # 共享核心层 (浏览器 + 桌面复用)
│   ├── app/                        # 浏览器扩展 composition root
│   ├── core/                       # 纯算法 (翻译、语言、热键、OCR 核心)
│   ├── features/                   # 纵向业务 feature
│   ├── platform/                   # 平台边界抽象
│   │   ├── browser/                # 浏览器扩展平台实现
│   │   ├── desktop/                # NEW: 桌面应用平台实现 (存储、HTTP、剪贴板、屏幕捕获、OCR Runner)
│   │   ├── offscreen/              # Offscreen 文档共享运行时
│   │   ├── storage/                # 存储抽象
│   │   └── http/                   # HTTP 客户端抽象
│   ├── providers/                  # 翻译供应商适配
│   ├── services/                   # 跨 feature 编排 (翻译 broker、配置、缓存)
│   ├── shared/                     # 无业务语义工具
│   └── ui/                         # 复用 Vue 组件、设计 token
├── desktop/                        # NEW: Ubuntu 桌面应用 (Tauri 2)
│   ├── src-tauri/                  # Rust 后端
│   │   ├── src/
│   │   │   ├── main.rs             # 入口
│   │   │   ├── commands/           # Tauri invoke 命令
│   │   │   │   ├── translation.rs  # 翻译调用桥接
│   │   │   │   ├── config.rs       # 配置读写
│   │   │   │   ├── clipboard.rs    # 剪贴板监听/写入
│   │   │   │   ├── screenshot.rs   # 区域截图 + OCR
│   │   │   │   ├── hotkey.rs       # 全局热键注册
│   │   │   │   ├── tray.rs         # 系统托盘
│   │   │   │   ├── window.rs       # 悬浮窗管理 (置顶、穿透、位置)
│   │   │   │   ├── ocr.rs          # OCR 引擎调度 (Tesseract/PaddleOCR)
│   │   │   │   └── text_extract.rs # 应用间文本提取 (AT-SPI/选区/剪贴板)
│   │   │   ├── platform/           # Wayland/X11 适配层
│   │   │   │   ├── wayland.rs
│   │   │   │   └── x11.rs
│   │   │   ├── store/              # 持久化 (SQLite + tauri-plugin-store)
│   │   │   └── updater/            # 自动更新
│   │   ├── Cargo.toml
│   │   ├── tauri.conf.json
│   │   └── build.rs
│   ├── src/                        # 前端 Vue 代码
│   │   ├── main.ts                 # 入口
│   │   ├── App.vue                 # 根组件 (托盘菜单、设置窗口)
│   │   ├── components/             # 桌面专用组件
│   │   │   ├── FloatingTranslator.vue  # 悬浮翻译窗口 (复用 floating-ball 逻辑)
│   │   │   ├── SelectionOverlay.vue    # 划词选择覆盖层
│   │   │   ├── TrayMenu.vue            # 系统托盘菜单
│   │   │   └── SettingsWindow.vue      # 设置窗口
│   │   ├── composables/            # 复用 + 桌面专用 composables
│   │   │   ├── useDesktopTranslation.ts
│   │   │   ├── useGlobalHotkey.ts
│   │   │   └── useScreenCapture.ts
│   │   ├── styles/                 # 桌面专用样式
│   │   └── platform/               # 前端平台适配 (invoke 封装)
│   ├── package.json                # 前端依赖 (复用根 package.json workspace)
│   ├── vite.config.ts              # Vite 配置 (复用根配置)
│   └── tsconfig.json
├── userscript/                     # Userscript 独立发布出口
├── docs/                           # 文档
├── tests/                          # 测试 (含桌面端测试)
│   ├── desktop/                    # NEW: 桌面端专用测试
│   │   ├── unit/
│   │   ├── integration/
│   │   └── e2e/
│   └── test-matrix.json            # 更新包含桌面端分类
├── scripts/                        # 构建/测试脚本
│   └── testing/                    # 测试运行器 (新增桌面端支持)
├── wxt.config.ts                   # WXT 配置 (浏览器扩展)
├── package.json                    # 根 workspace 配置
├── pnpm-workspace.yaml             # pnpm workspace (新增 desktop)
└── AGENTS.md                       # 本文件
```

## 依赖方向 (更新)

```text
entrypoints (browser)
    |
    v
src/app ---------> src/features ---------> src/services ---------> src/providers
    |                    |                       |                       |
    |                    +-------> src/core <----+                       |
    |                    |                                               |
    +--------------------+---------------> src/platform/browser <--------+
                                             |
                                             v
                                         src/shared

desktop/src-tauri (Rust backend)
    |
    +---> src/core (纯算法, 通过 FFI / wasm / 直接复用 TypeScript 编译后的 JS)
    +---> src/services (翻译编排, 通过 Tauri invoke 桥接)
    +---> src/providers (供应商适配, 通过 Tauri invoke 桥接)
    +---> src/platform/desktop (平台实现, Rust 原生)

desktop/src (Frontend Vue)
    |
    +---> src/ui (复用组件、token)
    +---> src/core (类型、纯函数)
    +---> src/services (view-model、协议类型)
    +---> src/features (公开 contract)
    +---> src/platform/desktop (前端平台适配层, invoke 封装)

硬规则：
- `src/core/**` 不得 import `entrypoints`、`desktop/`、Vue、WXT、Tauri、browser API、feature 或 platform 实现。
- `src/shared/**` 不得 import 任何业务层。
- `src/platform/desktop/**` 只实现平台抽象接口，不包含业务逻辑。
- feature 不得 import 另一个 feature 的内部文件；确需协作时通过公开 contract 或 service。
- provider 只处理供应商协议，不直接操作 DOM、Vue、配置页面或 runtime message。
- entrypoint 不直接 import feature 内部实现，只 import app composition root。
- desktop/src-tauri 不得 import 前端代码；只通过 Tauri IPC 通信。
- desktop/src 不得 import desktop/src-tauri 内部实现；只通过 invoke / 类型定义。
- 禁止新增跨层循环依赖。
- 兼容 re-export 只能位于明确的迁移白名单，并带 `@deprecated`。
```

## 翻译链路 (统一)

目标调用链 (浏览器扩展 / 桌面应用 统一)：

```text
feature (browser content / desktop frontend)
  -> services/translation/client (跨上下文请求 / Tauri invoke)
  -> broker (凭据校验、上下文、pending 去重、缓存)  [共享核心]
  -> provider registry
  -> provider adapter
  -> platform/http (browser: fetch / desktop: reqwest / tauri-plugin-http)
```

约束同架构设计文档。

## 桌面应用实施路线图

### Phase 0: 基础设施搭建 (Week 1-2)
- [ ] 在根 `package.json` 添加 `desktop` workspace，配置 `pnpm-workspace.yaml`
- [ ] 初始化 `desktop/` 目录：`cargo tauri init` + Vue 3 + TypeScript + Element Plus
- [ ] 配置 `tauri.conf.json`：窗口无边框、透明、置顶、穿透点击、隐藏任务栏图标
- [ ] 配置 `Cargo.toml` 核心依赖：`tauri`, `tauri-plugin-global-shortcut`, `tauri-plugin-clipboard-manager`, `tauri-plugin-store`, `tauri-plugin-sql`, `tauri-plugin-updater`, `tauri-plugin-single-instance`, `tauri-plugin-positioner`, `tokio`, `serde`, `anyhow`, `tracing`
- [ ] 建立 `src/platform/desktop/` 抽象层接口定义 (存储、HTTP、剪贴板、屏幕捕获、OCR、热键、托盘、窗口管理)
- [ ] 配置 GitHub Actions 矩阵构建 (ubuntu-22.04, ubuntu-24.04) 生成 `.deb` `.AppImage`
- [ ] 运行 `pnpm build:desktop` 验证基础构建

### Phase 1: 核心桥接与配置 (Week 2-3)
- [ ] 实现 `src/platform/desktop/config.ts` - 复用 `src/services/config` 核心逻辑，后端接 Tauri `tauri-plugin-store` + SQLite
- [ ] 实现 `src/platform/desktop/http.ts` - 复用 `src/platform/http` 接口，后端用 `reqwest` / `tauri-plugin-http`
- [ ] 实现 Rust 侧 `commands/config.rs`、`commands/translation.rs` - 暴露给前端的 `invoke` 命令
- [ ] 实现前端 `desktop/src/platform/desktop.ts` - `invoke` 封装、类型定义
- [ ] 实现配置迁移：从浏览器扩展导入/导出 (JSON 格式)
- [ ] 单测：配置读写、翻译调用链路 (Mock provider)

### Phase 2: 系统集成 - 热键、托盘、窗口 (Week 3-4)
- [ ] Rust 侧 `commands/hotkey.rs` - 全局热键注册 (`Ctrl+Shift+T` 等)，支持动态修改
- [ ] Rust 侧 `commands/tray.rs` - 系统托盘图标、右键菜单 (显示/隐藏、设置、退出)
- [ ] Rust 侧 `commands/window.rs` - 悬浮窗创建、显示/隐藏、位置计算 (鼠标附近/屏幕中心)、置顶、点击穿透、动画
- [ ] 前端 `FloatingTranslator.vue` - 复用 `src/features/floating-ball` 逻辑与 UI，适配桌面无边框窗口
- [ ] 前端 `TrayMenu.vue` - 托盘菜单 UI (通过 `tauri-plugin-positioner` 定位)
- [ ] Wayland/X11 适配：`wlr-layer-shell` (Wayland 置顶层)、`xdg-foreign` (跨应用)、X11 `_NET_WM_STATE_ABOVE`
- [ ] 单测/集成测：热键触发、托盘菜单、窗口显隐、多显示器位置

### Phase 3: 划词翻译核心 (Week 4-5)
- [ ] 文本获取策略 (优先级降序)：
  1. Accessibility (AT-SPI) - `atspi` crate / `libatspi` 绑定，获取焦点控件选区文本
  2. 剪贴板轮询 - 模拟 `Ctrl+C` 复制，读取剪贴板，恢复原内容
  3. 主动选区模式 - 全屏透明覆盖层，用户框选区域，OCR 识别
- [ ] Rust 侧 `commands/text_extract.rs` - 统一文本提取入口，策略降级
- [ ] 前端 `SelectionOverlay.vue` - 全屏选区覆盖层 (类似 Flameshot/ShareX)，支持矩形/自由形状
- [ ] 复用 `src/features/selection-translation` 核心逻辑 (协议、候选发现、翻译调用)
- [ ] 翻译结果展示：悬浮窗 `FloatingTranslator.vue` 显示双语对照、复制、朗读、收藏
- [ ] 集成测：在 GNOME Terminal、VS Code、Firefox、LibreOffice 中划词翻译

### Phase 4: 截图 OCR 与图片翻译 (Week 5-6)
- [ ] Rust 侧 `commands/screenshot.rs` - 区域截图 (交互式选择)、全屏截图、窗口截图
- [ ] Rust 侧 `commands/ocr.rs` - OCR 引擎调度：
  - 本地：Tesseract (通过 `tesseract` crate / 系统库) / PaddleOCR (ONNX Runtime, 复用现有 `ppu-paddle-ocr` 模型)
  - 云端：复用现有翻译 provider 的图片翻译能力 (Google/百度/阿里云 OCR API)
- [ ] 复用 `src/features/image-translation` / `src/features/area-translation` 核心逻辑 (文本区域检测、翻译渲染)
- [ ] 前端：截图工具栏、OCR 结果编辑、翻译叠加层
- [ ] 支持划词翻译时自动 OCR (无法通过 AT-SPI/剪贴板获取文本时降级)
- [ ] 性能基准：截图到译文显示 < 2s (本地模型)

### Phase 5: 全文翻译、词书、历史记录、设置 (Week 6-7)
- [ ] 全文翻译窗口：复用 `src/features/full-page-translation` / `src/features/document-translation` 逻辑，适配桌面窗口
- [ ] 词书：复用 `src/features/vocabulary` 完整功能 (导入/导出/复习/同步)
- [ ] 历史记录：翻译历史查看、搜索、删除、导出
- [ ] 设置窗口 `SettingsWindow.vue`：复用 `src/features/settings` 所有配置项 + 桌面专用 (热键自定义、OCR 引擎选择、启动项、代理、主题)
- [ ] 云同步：复用 `src/services/sync` (Google Drive / WebDAV)，桌面端通过 Tauri HTTP 调用

### Phase 6: 打包、签名、自动更新、发布 (Week 7-8)
- [ ] `.deb` 包元数据：`control` 文件、依赖 (`libwebkit2gtk-4.1-0`, `libayatana-appindicator3-1`, `gir1.2-atspi-2.0`, `tesseract-ocr` 可选)、`postinst`/`prerm` 脚本
- [ ] `.AppImage` 构建：`tauri-action` + `linuxdeploy` + `appimagetool`
- [ ] 代签：`tauri-plugin-updater` 需要 Ed25519 签名，配置 GitHub Releases 发布流程
- [ ] 自动更新：应用启动检查、后台下载、重启安装、版本回滚
- [ ] 单实例锁：`tauri-plugin-single-instance` 防止多开，二次启动激活主窗口
- [ ] 系统集成：`.desktop` 文件、MIME 类型、图标主题 (hicolor/scalable)、Wayland 协议声明
- [ ] 发布清单：CHANGELOG、隐私政策、权限说明、最低系统要求 (Ubuntu 22.04+ / glibc 2.35+ / WebKitGTK 2.40+)

### Phase 7: 质量门禁与回归 (持续)
- [ ] 扩展 `tests/test-matrix.json` 包含桌面端分类
- [ ] 新增 `pnpm test:desktop:*` 命令族
- [ ] CI 矩阵：`ubuntu-22.04` (X11 默认) + `ubuntu-24.04` (Wayland 默认) + `ubuntu-latest`
- [ ] E2E 测试在虚拟显示器 (Xvfb + Weston) 运行
- [ ] 性能回归基准纳入 CI
- [ ] 文档更新：`docs/desktop/` 安装指南、开发指南、架构文档、Wayland/X11 差异说明

## 当前进度 (2026-11-23 更新)

| 阶段 | 状态 | 说明 |
|------|------|------|
| Phase 0: 基础设施 | ✅ 完成 | Tauri 2.x + Vue 3 + TS + Element Plus 初始化完成，构建产物已生成 (binary ~18MB, .deb 7.9MB, .AppImage 89MB, .rpm 7.9MB) |
| Phase 1: 核心桥接 | ✅ 完成 | 前端平台适配层 (desktop.ts, config.ts, http.ts) 完整，Rust 侧 config_get/set/remove、http_request、settings import/export 命令已实现，配置持久化 (store + SQLite) 与 HTTP 桥接 (reqwest) 就绪 |
| Phase 2: 系统集成 | ✅ 完成 | 系统托盘菜单、悬浮窗/设置窗口管理 (无边框、透明、置顶、穿透点击、跳过任务栏)、Wayland/X11 能力检测、平台抽象层 (screenshot/clipboard/text_extract/window/tray/hotkey) 已实现。**全局热键已实现** (使用 `global-hotkey` crate 替代 tauri-plugin-global-shortcut，支持 Ctrl+Shift+T 等动态配置)。App 可正常启动运行，托盘交互正常。 |
| Phase 3: 划词翻译 | ✅ 完成 | 核心 MVP 功能完成。`commands/text_extract.rs` 三策略降级 (AT-SPI 原生 Rust `atspi` crate 0.6.4)、前端 `SelectionOverlay.vue` (Flameshot 风格全屏选区)、`FloatingTranslator.vue` 集成 OCR/提取文本事件、平台 API `extractText`/`ocrFromImage`/`captureScreenshot`、前端完整集成 (App.vue 事件路由、v-model 绑定)、AT-SPI → Clipboard → OCR 自动降级链路。AT-SPI 使用 zbus 直连 DBus，遍历应用树查找 Focused + Text 接口的选区文本。 |
| Phase 4: 截图 OCR | 🟡 进行中 | **截图工具栏已实现** (Flameshot 风格): SelectionOverlay.vue 新增 toolbar (OCR、翻译、复制、保存、取消)、保存图片命令 `save_image`、截图平台抽象层 (grim/slurp Wayland, maim/import X11)。OCR 引擎: Tesseract CLI 就绪、PaddleOCR/云端存根。待完成: Tesseract 系统依赖安装、PaddleOCR 集成、多显示器支持。 |
| Phase 5: 全功能 | ⬜ 规划中 | 依赖 Phase 4 完成 |
| Phase 6: 发布 | 🟡 就绪 | .deb/.AppImage/.rpm 构建流程已就绪，待代签与自动更新配置 |
| Phase 7: 质量门禁 | ⬜ 规划中 | 全程并行，需扩展测试矩阵和 CI 配置 |

## 下一步行动 (立即可执行)

**Phase 0 ✅ 完成，Phase 1 ✅ 完成，Phase 2 ✅ 完成，Phase 3 ✅ 完成，Phase 4 🟡 进行中 (截图工具栏已实现)**。当前重点：**安装系统依赖并验证完整 OCR 流程**：

1. **安装 Phase 4 系统依赖** (需 sudo)：
   ```bash
   sudo apt-get update && sudo apt-get install -y tesseract-ocr tesseract-ocr-chi-sim tesseract-ocr-eng grim slurp maim xclip xsel ydotool xdotool wl-clipboard
   ```

2. **验证完整截图 OCR 流程**：
   - Ctrl+Shift+T → 悬浮窗显示 → 点击 "Screenshot OCR Translation" (托盘菜单) 或右键托盘 → 选择区域 → 工具栏点击 "OCR" → 识别文本复制到剪贴板
   - 选择区域 → 工具栏点击 "Translate" → 识别文本自动翻译并在悬浮窗显示

3. **优化 Phase 4**：
   - 多显示器支持
   - PaddleOCR ONNX Runtime 集成 (复用现有模型)
   - 截图编辑/标注工具 (矩形、箭头、文字)

4. **配置 CI/CD**：
   - GitHub Actions workflow `.github/workflows/desktop.yml` (ubuntu-22.04/ubuntu-24.04 矩阵)
   - 扩展 `tests/test-matrix.json` 包含桌面端分类
   - 新增 `pnpm test:desktop:*` 命令族 (unit/integration/e2e)
   - 虚拟显示器 (Xvfb + Weston) E2E 测试环境

5. **启动 Phase 5 (全功能)**：
   - 全文翻译窗口 (复用 `src/features/full-page-translation`)
   - 词书完整功能 (复用 `src/features/vocabulary`)
   - 历史记录、设置窗口完善

---

**注意**：本文件作为项目级指令，随会话持久化。会话结束后，新会话阅读此文件即可了解完整上下文、架构约束、实施路线图和当前进度，无需重复解释。