# Any CLI Proxy (`any-cli-proxy`) 技术方案与安全白皮书

> **核心定位**：不逆向、不抓包、不伪造 TLS/HTTP 指纹、不注入或篡改官方客户端，仅通过操作系统标准伪终端（PTY）托管原版 CLI Agent，实现**极高账号安全性、零封号擦边风险、全链路可审计**的 OpenAI 兼容网关与终端控制接口。

---

## 1. 背景与为什么选择“原生终端代理”路线？

市面上常见的 CLI 转 API 工具大多采用**逆向协议 / 抓包提取凭据 / Hook 注入 / 伪造客户端头**等方式：
- 一旦官方服务端升级 TLS 指纹校验（JA3/JA4）、设备签名、挑战验证或策略风控，极易触发**限流、风控甚至永久封号**；
- 抽出 OAuth Token / Cookie 在异构网络或异常并发下直接发包，与官方客户端行为特征严重不符，无法满足金融、政企、大型研发团队的账号安全与审计合规要求。

**`any-cli-proxy` 选择完全不同的工程哲学：**
1. **官方原版 CLI 真实运行**：进程内运行的就是用户本机官方安装的原版 `codex`、`claude`、`codebuddy`、`agy` 等程序，本身走官方自己的认证、加密通道、TLS 栈与重连机制；
2. **仅做标准终端 I/O**：网关只通过标准 `tmux` / `ConPTY` 向终端输入提示词并读取终端输出（或只读本地 CLI 自己落盘的原生会话 JSONL），**没有任何擦边、逆向或内存侵入动作**；
3. **全程所见即所得**：每一次 API 请求都真实地跑在一个可见终端会话里，管理员随时可在 Web UI (`xterm.js`) 或桌面 GUI (`egui`) 实时旁观、人工接管或审计全部交互上下文。

---

## 2. 总体系统架构

```mermaid
flowchart TB
    subgraph Clients["1. 接入层（标准协议）"]
        C1["OpenAI 客户端<br/>Cursor / Open WebUI / Cherry Studio / sub2api"]
        C2["自动化与终端编排<br/>curl / CI 脚本 / 多 Agent 调度"]
    end

    subgraph Gateway["2. Any CLI Proxy Rust 网关 (Axum + Tokio)"]
        AUTH["常量时间 API Key 鉴权<br/>& 模型白名单 (allowed_models)"]
        OAI["OpenAI 协议适配层<br/>/v1/models · /v1/models/{id}<br/>/v1/chat/completions · /v1/responses"]
        TERMAPI["终端读写与控制 API<br/>/api/terminals (#index / name / id)<br/>可选独立监听 --terminal-api-listen"]
        ROUTER["会话路由与隔离守卫<br/>(previous_response_id + 前缀哈希 + owner_key_id)"]
    end

    subgraph Runtime["3. 跨平台原生终端运行时（无侵入托管）"]
        LINUX["Linux: 隔离 tmux socket<br/>(tmux -L acp_<id>，支持服务重启自动重连)"]
        WIN["Windows: 原生 ConPTY<br/>(powershell.exe / cmd.exe，免装 tmux)"]
        OBS["状态感知与输出提取<br/>• TUI 状态栏模型/思考强度识别<br/>• Codex 原生 rollout-*.jsonl 只读精确解析<br/>• 通用 TUI 差分清洗提取<br/>• 可选本地额度轮换 hook"]
    end

    C1 -->|HTTP / SSE + Bearer Key| AUTH
    C2 -->|REST + 可选鉴权| TERMAPI
    AUTH --> OAI --> ROUTER
    TERMAPI --> ROUTER
    ROUTER --> LINUX
    ROUTER --> WIN
    LINUX --> OBS
    WIN --> OBS
```

### 分层职责

1. **接入与安全边界层**（[config.rs](../src/config.rs)）
   - 使用 `subtle::ConstantTimeEq` 进行常量时间 API Key 校验；
   - 每个 API Key 可配置独立 `allowed_models` 白名单（精确限制模型访问范围）；
   - 支持双端口/双面隔离：主服务暴露 Web UI + `/v1/*`，控制接口 `/api/terminals*` 可通过 `--terminal-api-listen 127.0.0.1:18790` 仅绑定回环地址，并可开启 `--terminal-api-auth` 强制鉴权。
2. **协议适配与多轮会话隔离层**（[llm.rs](../src/routes/llm.rs)、[manager.rs](../src/terminal/manager.rs)）
   - 对外严格对齐 OpenAI Schema：
     - `/v1/chat/completions`：含 `service_tier`、`system_fingerprint`、`refusal`、`logprobs`、`stream_options.include_usage` 及完整 `prompt_tokens_details` / `completion_tokens_details`；
     - `/v1/responses`：支持 `instructions`、`previous_response_id`、`reasoning.effort` 及官方 9 段式 `sequence_number` SSE 生命周期；
   - **严格对话隔离（永不串台）**：
     - 携带 `previous_response_id` 时校验所属 `owner_key_id` 与模型一致后精准续聊（`turn_mode: continue`）；
     - `chat/completions` 根据消息前缀规范化哈希（`canonical_messages_hash`）精确匹配历史对话末尾，只有完全吻合且属于同一 Key 才续聊；修改历史、切换话题或并发新请求自动拉起全新隔离终端（`turn_mode: new`）；
     - 达到 `max_sessions` 时按 LRU 淘汰空闲终端，超过 `idle_ttl_secs` 自动回收。
3. **跨平台终端托管驱动层**（[session.rs](../src/terminal/session.rs)、[tmux.rs](../src/terminal/tmux.rs)）
   - **Linux**：为每个终端分配独立隔离的 tmux socket（`tmux -L acp_<id>`），`gemini-proxy` 服务重启时通过 `sessions.json` 自动重新附着存活终端，上下文零丢失；
   - **Windows**：直接调用原生 ConPTY（`portable-pty` 拉起 `powershell.exe` / `cmd.exe`），无需 WSL 或第三方 `tmux` 即可开箱即用。
4. **无侵入状态感知与精确提取层**（[agent.rs](../src/terminal/agent.rs)）
   - **冷启动就绪检测**：等待 TUI 完全渲染（如 Codex 出现输入符且避开瞬态 `default` 状态、CodeBuddy/Claude 渲染完成），避免提示词过早发送；
   - **模型与思考强度自动对齐**：解析 `reasoning_effort` / `reasoning.effort`，对比终端实时感知的模型与推理档位，必要时自动发送标准用户指令（如 `/model gpt-5.6-sol --reasoning=max`）并校验提交回执；
   - **原生日志优先 + 差分降级**：
     - 在 Linux 上通过只读跟踪 Codex CLI 自己打开的 `rollout-*.jsonl`，在 `task_complete` / `turn_aborted` 时 100% 精确提取 `final_answer`、真实 `cached_tokens` / `reasoning_tokens` 用量以及上游错误；
     - 其他 Agent（Claude Code / CodeBuddy / Antigravity / 任意 shell CLI）采用“基线差分 + 智能体耗时/状态栏清洗 + 上游错误识别（转标准 HTTP 502）”机制，兼顾通用性与洁净度；
   - **斜杠命令原生兼容**：单行 `/status`、`/compact` 等管理命令保留结构化边框并识别 `compacting` 忙态，不触发不必要的等待超时。
5. **终端直接读写与编排 API**（[terminal_api.rs](../src/routes/terminal_api.rs)）
   - 每个终端拥有持久化从 `1` 开始的索引序号（`index`）与可修改名称（`name`），支持通过 `#1`、`1`、`name` 或 `id` 读写输出（含 `since_seq` 增量读取）、重命名、直接发送按键输入或 `wait_reply: true` 同步取回回复。

---

## 3. 核心优势对比

| 评估维度 | 逆向协议 / Token 提取反代 | 一次性 `subprocess` 包装 | **Any CLI Proxy（原生终端托管）** |
| :--- | :--- | :--- | :--- |
| **账号封号风险** | **高**（伪造指纹、非法抽凭据易触发风控） | 低 | **极低 / 合规安全**（官方原版 CLI 原生运行，行为与真人使用完全一致） |
| **合规与可审计性** | 差（黑盒流量重放） | 一般 | **高**（所有输入输出在真实 PTY 中全程可视、可录像/快照审计） |
| **客户端版本升级适应性** | 差（协议微调即大面积报错） | 中 | **强**（官方 CLI 升级后照常输入输出即可工作） |
| **多轮上下文性能** | 每次全量重传 Token | 每次冷启动进程，无状态 | **有状态长驻温池**，续聊直接增量追加，低延迟省 Token |
| **跨对话隔离能力** | 依赖客户端传参 | 天然隔离但无并发状态 | **Key + 前缀哈希 + `previous_response_id` 严格隔离** |
| **可交互性与排障** | 仅文本日志 | 无交互终端 | **内置 Web `xterm.js` + 原生桌面 GUI**，随时人工接管 |

---

## 4. 高安全合规场景部署建议

1. **最小权限网络隔离**：若仅供给本机 `sub2api` / 本地 IDE 或内网网关调用，启动时指定 `--host 127.0.0.1`；需要拆分控制面时，主端口对外提供 `/v1/*`，将终端控制 API 通过 `--terminal-api-listen 127.0.0.1:18790 --terminal-api-auth` 锁定在本地。
2. **专用工作目录与模型白名单**：为不同用途创建多把 API Key 并显式配置 `allowed_models`，同时在模型配置中为不同安全等级的任务指定独立的 `cwd` 沙箱目录。
3. **凭据留在本机官方 CLI**：所有账号认证完全由官方 CLI 自行保管与刷新，网关配置文件（`<data-dir>/config.json`）内不存放任何第三方厂商账号密码或 OAuth Refresh Token。
