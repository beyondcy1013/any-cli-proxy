<div align="center">

# Any CLI Proxy (`any-cli-proxy`)

**把运行在真实终端里的任意 CLI AI Agent 代理成标准 OpenAI 兼容 LLM API 与终端消息网关。**

*支持 Codex CLI · Claude Code · CodeBuddy · Gemini CLI 等终端交互式智能体*

[![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)](https://www.rust-lang.org/)
[![npm](https://img.shields.io/badge/npm-any--cli--proxy-cb3837?logo=npm)](#方式二通过-npm-安装)
[![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-blue)](#快速开始)
[![API](https://img.shields.io/badge/OpenAI%20Compatible-Chat%20%26%20Responses-10a37f)](#openai-兼容接口)
[![UI](https://img.shields.io/badge/UI-Web%20终端%20%2B%20原生桌面%20GUI-purple)](#两种使用方式)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

[English](README.md) | [简体中文](README_CN.md) | [技术方案与安全白皮书](docs/ARCHITECTURE.md)

</div>

---

## 核心优点：为什么更安全、适合高合规场景？

与“抓包逆向私有接口 / 提取 Cookie 或 OAuth Token 模拟发包 / 二进制注入 Hook”不同，**Any CLI Proxy 100% 运行官方原版 CLI 客户端**，本质上只是通过系统标准终端（Linux `tmux` / Windows `ConPTY`）替你完成“**输入提示词 → 读取终端输出**”：

- **百分百原生正常运行，无擦边、无封号风险**：网络栈、TLS 指纹、登录鉴权与请求节奏全部来自官方原版客户端自身，不触碰任何协议逆向、伪造请求头或账号凭据窃取，从根源上规避封号与风控隐患。
- **零入侵、全链路可视可审计**：每次 API 调用都对应一个真实可观察的终端会话，管理员可在 Web `xterm.js` 终端或原生桌面 GUI 中实时旁观、人工介入或导出快照，非常适合**政企、金融、核心研发团队等对账号安全、数据合规与审计透明度要求极高的场景**。
- **有状态长驻终端 + 严格会话隔离**：不像每次请求冷启动一次 CLI 进程那样缓慢且浪费 Token，常驻会话池保留完整上下文，同时通过 `owner_key_id`、`previous_response_id` 与消息前缀哈希严格隔离不同会话，绝不串台。

> 详细原理、分层架构图与安全部署实践见 [技术方案与安全白皮书 (`docs/ARCHITECTURE.md`)](docs/ARCHITECTURE.md)。

---

## 为什么选择 Any CLI Proxy？

很多强大的 AI 编程智能体（**Codex CLI**、**Claude Code**、**CodeBuddy**、**Gemini CLI** 等）以交互式终端 TUI 形式运行，无法直接接入 Cursor、Open WebUI、Cherry Studio、OneAPI 或 `sub2api`。

**Any CLI Proxy**（`any-cli-proxy`）用 Rust 在真实终端 PTY（Linux 下基于隔离 `tmux` socket，Windows 下基于原生 `ConPTY`，无需 `tmux`）之上构建了一层轻量、可靠的 OpenAI API + 终端控制网关，既保留多轮会话状态，又严格隔离不同会话避免上下文串台。

### 核心特性

| 特性 | 说明 |
| :--- | :--- |
| **Linux & Windows 跨平台** | Linux 使用隔离 `tmux -L acp_<id>` 会话（重启不丢终端）；Windows 原生使用 `ConPTY`（PowerShell / cmd），无需安装 `tmux`。 |
| **Web 页面 + 原生桌面 GUI 双模式** | 既可运行服务端 + `xterm.js` **Web 控制台**（`any-cli-proxy`），也可直接运行带内置服务的 **`eframe`/`egui` 原生桌面程序**（`any-cli-proxy-gui`）。 |
| **与官方 OpenAI API 高度一致** | 支持 `/v1/models`、`/v1/models/{id}`、`/v1/chat/completions`（含 `stream_options.include_usage`）、`/v1/responses`（标准 9 段式 `sequence_number` SSE 生命周期 + `previous_response_id`）、`reasoning_effort` / `reasoning.effort` 透传，以及 Codex 原生 `rollout` 精确回复与真实 `cached_tokens` / `reasoning_tokens` 提取。 |
| **终端读写 / 发送消息 API** | 内置 `/api/terminals` REST 接口（可通过 `--terminal-api-listen` 独立监听控制端口），支持通过 **1 开始的索引序号（`index` / `#1`）**、**名称（`name`）** 或 **ID** 读取输出、重命名与发送消息。 |
| **严格的新旧对话隔离** | 通过 `previous_response_id`、对话历史前缀哈希与 `owner_key_id` 精确区分**新对话 (`new`)** 与**续聊 (`continue`)**，杜绝跨用户/跨线程串台。 |
| **API Key ↔ 模型白名单鉴权** | 每个 API Key 可独立配置 `allowed_models` 权限边界，常量时间校验。 |
| **按需自动拉起与 LRU 回收** | 收到请求但暂无空闲终端时自动拉起对应 CLI Agent；超出 `max_sessions` 或 `idle_ttl_secs` 自动回收。 |
| **模型 / 思考强度感知与自动切换** | 实时感知终端内当前模型与推理强度，不一致时自动执行 `/model <target> --reasoning=<level>` 切换。 |
| **额度耗尽感知与自动换号** | 识别终端输出的额度不足提示，并通过本地轮换接口（`ACCOUNT_ROTATOR_ADDR` + `ACCOUNT_ROTATOR_TOKEN_FILE`）自动换号重试。 |

---

## 两种使用方式

| 可执行文件 | 模式 | 适用场景 |
| :--- | :--- | :--- |
| `any-cli-proxy` / `any-cli-proxy.exe` | **服务端 + Web 页面** | Linux 服务器、`systemd` 后台常驻、局域网共享（浏览器打开 `http://<IP>:18789/`） |
| `any-cli-proxy-gui` / `any-cli-proxy-gui.exe` | **原生桌面 GUI + 内置 Web 服务** | Windows / Linux 桌面用户双击即用：内置服务器、实时会话列表、对话测试面板、一键复制 API Key |

---

## 快速开始

### 方式一：一句话交给 AI 全自动安装配置（推荐）

把下面这句话直接发给 Claude Code / Codex / Cursor / Antigravity：

> **提示词：**
> `请查看 https://github.com/beyondcy1013/any-cli-proxy ，根据当前系统从 https://github.com/beyondcy1013/any-cli-proxy/releases/latest 下载对应的预编译二进制（Linux 选 any-cli-proxy-linux-x86_64，Windows 选 any-cli-proxy-windows-x86_64.exe），检测本机已安装的 codex / claude / codebuddy 等 CLI，启动 Any CLI Proxy（127.0.0.1:18789），配置好可用终端实例并验证 /health 与 /v1/models 接口通过。`

---

### 方式二：一行命令直装预编译版（Linux / Windows）

也可前往 [**GitHub Releases**](https://github.com/beyondcy1013/any-cli-proxy/releases) 手动下载对应平台文件：

- **Linux**: `any-cli-proxy-linux-x86_64`（服务端/Web） · `any-cli-proxy-gui-linux-x86_64`（原生桌面 GUI）
- **Windows**: `any-cli-proxy-windows-x86_64.exe`（服务端/Web） · `any-cli-proxy-gui-windows-x86_64.exe`（原生桌面 GUI）

```bash
# Linux 一行下载并启动
curl -fsSL https://github.com/beyondcy1013/any-cli-proxy/releases/latest/download/any-cli-proxy-linux-x86_64 -o any-cli-proxy && chmod +x any-cli-proxy && ./any-cli-proxy --host 127.0.0.1 --port 18789 --open
```

```powershell
# Windows PowerShell 一行下载并启动（无需 tmux / WSL）
irm https://github.com/beyondcy1013/any-cli-proxy/releases/latest/download/any-cli-proxy-windows-x86_64.exe -OutFile any-cli-proxy.exe; .\any-cli-proxy.exe --open
```

Windows 桌面用户也可直接下载双击 `any-cli-proxy-gui-windows-x86_64.exe`（基于原生 ConPTY，无需 `tmux`）。

> **Linux 环境依赖**：请确保已安装 `tmux`（`apt install tmux` 或 `dnf install tmux`）。

---

### 方式三：本地 npm 包装包

仓库内自带 [`npm/`](npm/README.md) 本地包装包（暂未发布至 npmjs，推荐优先使用上方 Release 直装）：

```bash
cd npm && npm install -g .
any-cli-proxy --host 127.0.0.1 --port 18789 --open
```

---

### 方式四：源码编译

```bash
git clone https://github.com/beyondcy1013/any-cli-proxy.git
cd any-cli-proxy

# 仅编译服务端 + Web UI
cargo build --release

# 同时编译服务端与原生桌面 GUI
cargo build --release --features gui
```

---

### 方式四：配置 Linux `systemd` 系统服务

仓库提供了通用模板 [`deploy/any-cli-proxy.service.example`](deploy/any-cli-proxy.service.example)：

```bash
sudo mkdir -p /opt/any-cli-proxy /var/lib/any-cli-proxy
sudo cp target/release/any-cli-proxy /opt/any-cli-proxy/any-cli-proxy
sudo cp deploy/any-cli-proxy.service.example /etc/systemd/system/any-cli-proxy.service
sudo systemctl daemon-reload
sudo systemctl enable --now any-cli-proxy
```

---

## OpenAI 兼容接口

| 方法 | 路径 | 用途 |
| :--- | :--- | :--- |
| `GET` | `/v1/models`（或 `/models`） | 列出当前 API Key 有权访问的模型 |
| `GET` | `/v1/models/{id}`（或 `/models/{id}`） | 查询单个模型信息 |
| `POST` | `/v1/chat/completions`（或 `/chat/completions`） | Chat Completions（支持 `stream`、`stream_options.include_usage`、`reasoning_effort`） |
| `POST` | `/v1/responses`（或 `/responses`） | Responses API（支持 `previous_response_id` 续聊、`reasoning.effort`、9 段标准 SSE） |
| `GET` | `/health` | 健康检查（返回 `{"ok":true,"service":"any-cli-proxy"}`） |

### 响应头观测字段

- `x-any-cli-proxy-session-id`：本次实际执行的终端会话 ID
- `x-any-cli-proxy-turn-mode`：`new`（新对话）或 `continue`（延续老对话）
- `x-any-cli-proxy-detected-model`：终端内实际感知到的 Agent 模型
- `x-any-cli-proxy-requested-effort` / `x-any-cli-proxy-detected-effort`：请求与实际生效的思考强度
- `x-any-cli-proxy-model-switched`：若触发了 `/model` 自动切换，显示目标模型与强度
- `x-any-cli-proxy-account-rotated`：若触发了额度不足自动换号，显示新账号标识

---

## 终端消息读写接口（`/api/terminals`）

支持通过持久化 **1 开始索引序号（`index` / `#1`）**、**终端名（`name`）** 或 **ID** 识别各个终端，并可通过 `--terminal-api-listen 127.0.0.1:18790` 单独监听控制端口：

```bash
# 列出所有终端（含 index、id、name、output_seq）
curl http://127.0.0.1:18789/api/terminals

# 按序号向 #1 终端发送输入
curl -X POST http://127.0.0.1:18789/api/terminals/1/send \
  -H "Content-Type: application/json" \
  -d '{"message":"echo hello","send_enter":true}'

# 按终端名发消息并同步等待智能体回复
curl -X POST http://127.0.0.1:18789/api/terminals/send \
  -H "Content-Type: application/json" \
  -d '{"name":"coder-1","message":"总结进度","wait_reply":true}'

# 读取终端输出（支持 ?lines=、?tail=、?since_seq= 增量 delta_text）
curl "http://127.0.0.1:18789/api/terminals/1/messages?lines=100"

# 重命名终端
curl -X PATCH http://127.0.0.1:18789/api/terminals/1 \
  -H "Content-Type: application/json" \
  -d '{"name":"coder-1"}'
```

---

## 常见启动参数与环境变量

环境变量优先读取 `ANY_CLI_PROXY_*`，同时自动兼容旧前缀 `GEMINI_PROXY_*`：

| 参数 | 默认值 | 环境变量 | 说明 |
| :--- | :--- | :--- | :--- |
| `--host` | `0.0.0.0` | `ANY_CLI_PROXY_HOST` | 监听地址（仅本机访问可改为 `127.0.0.1`） |
| `--port` | `8787` | `ANY_CLI_PROXY_PORT` | 主 HTTP / WebSocket 监听端口 |
| `--terminal-api-listen` | *(无)* | `ANY_CLI_PROXY_TERMINAL_API_LISTEN` | 可选：为 `/api/terminals*` 额外绑定独立地址（`HOST:PORT`） |
| `--terminal-api-auth` | `false` | `ANY_CLI_PROXY_TERMINAL_API_AUTH` | 是否强制 `/api/terminals*` 携带 API Key |
| `--data-dir` | `./data` | `ANY_CLI_PROXY_DATA_DIR` | `config.json` 与 `sessions.json` 存储目录 |
| `--idle-quiesce-ms` | `1500` | `ANY_CLI_PROXY_IDLE_QUIESCE_MS` | 终端停止输出后等待收敛的静默毫秒数 |
| `--timeout-secs` | `180` | `ANY_CLI_PROXY_TIMEOUT_SECS` | 单轮对话最大等待超时（秒） |
| `--open` | `false` | `ANY_CLI_PROXY_OPEN_BROWSER` | 启动后自动打开浏览器 Web 控制台 |

---

## 社区致谢

本项目认可并支持 [LINUX DO](https://linux.do/) 社区的开源分享精神，感谢社区为开发者提供真诚、友善、团结、专业的技术交流与开源展示平台。

---

## 开源协议

基于 [MIT License](LICENSE) 开源。
