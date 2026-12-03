<div align="center">

# Any CLI Proxy (`any-cli-proxy`)

**Turn any CLI AI coding agent running in a real terminal into a standard OpenAI-compatible LLM API & terminal message gateway.**

*Codex CLI · Claude Code · CodeBuddy · Gemini CLI · Any Interactive TUI/Shell Agent*

[![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)](https://www.rust-lang.org/)
[![npm](https://img.shields.io/badge/npm-any--cli--proxy-cb3837?logo=npm)](#option-b-install-via-npm)
[![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-blue)](#quick-start)
[![API](https://img.shields.io/badge/OpenAI%20Compatible-Chat%20%26%20Responses-10a37f)](#openai-api-endpoints)
[![UI](https://img.shields.io/badge/UI-Web%20Terminal%20%2B%20Native%20GUI-purple)](#two-ways-to-use)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

[English](README.md) | [简体中文](README_CN.md) | [Architecture & Security](docs/ARCHITECTURE.md)

</div>

---

## Core Advantages: 100% Native Execution & Account Safety

Unlike reverse-engineered proxies, private-protocol spoofing, cookie/token extraction, or binary injection hooks, **Any CLI Proxy runs the official unmodified CLI agents directly** in a standard OS PTY (`tmux` on Linux, `ConPTY` on Windows). It strictly sends standard terminal input and reads terminal output — **nothing shady, nothing reverse-engineered**:

- **Zero Ban Risk & Native Compliance**: TLS fingerprints, auth flows, headers, and rate behavior come straight from the official CLI binary itself. Zero protocol reverse-engineering, zero spoofing, and zero credential harvesting.
- **Zero-Intrusion & Full Auditability**: Every API call executes inside a real, observable terminal session that administrators can inspect live in the Web `xterm.js` console or Desktop GUI — ideal for **high-security, regulated, and enterprise engineering environments**.
- **Warm Stateful Sessions with Strict Isolation**: Keeps live sessions warm to avoid cold-start overhead while enforcing strict tenant/thread isolation via `owner_key_id`, `previous_response_id`, and canonical message-prefix hashes.

> See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the full technical architecture and high-security deployment guide.

---

## Why Any CLI Proxy?

CLI agents (**OpenAI Codex CLI**, **Claude Code**, **CodeBuddy**, **Gemini CLI**, etc.) live inside interactive terminal sessions. **Any CLI Proxy** (`any-cli-proxy`) wraps real terminal PTYs (`tmux` on Linux, `ConPTY` on Windows) behind a high-performance Rust HTTP/WebSocket gateway so **any OpenAI client** — Cursor, Open WebUI, Continue, Cherry Studio, OneAPI, `sub2api`, or `curl` — as well as automation tools via the Terminal Message API can call them directly.

Unlike naive `subprocess` wrappers that spawn stateless one-shot processes per request, **any-cli-proxy keeps live, stateful agent sessions warm** while enforcing strict multi-tenant conversation isolation.

### Key Highlights

| Feature | What It Does |
| :--- | :--- |
| **Linux & Windows Cross-Platform** | Uses isolated `tmux` sockets (`tmux -L acp_<id>`) on Linux and native `ConPTY` (`powershell.exe` / `cmd.exe`, no `tmux` required) on Windows. |
| **Dual Mode: Web UI + Native GUI** | Run headless with an embedded `xterm.js` **Web Console** (`any-cli-proxy`), or launch the native **`eframe`/`egui` Desktop GUI** (`any-cli-proxy-gui`) with built-in server & chat diagnostics. |
| **Full OpenAI API Parity** | Supports `/v1/models`, `/v1/models/{id}`, `/v1/chat/completions` (`stream_options.include_usage`), `/v1/responses` (full 9-event SSE lifecycle + `previous_response_id`), `reasoning_effort` / `reasoning.effort`, and native Codex rollout JSONL token extraction (`cached_tokens`, `reasoning_tokens`). |
| **Terminal Message Read/Send API** | Built-in `/api/terminals` REST API (optionally bound to a dedicated address via `--terminal-api-listen`) to address live terminals by stable 1-based `#index`, `name`, or `id`. |
| **Strict Conversation Isolation** | Automatically distinguishes **new conversations** vs **continuations** using `previous_response_id`, conversation message-prefix hashes, and owner API key binding. |
| **On-Demand Auto-Launch & LRU Eviction** | Automatically spawns and settles the right CLI agent session when idle sessions aren't available, and reaps idle sessions when `max_sessions` or `idle_ttl_secs` is reached. |
| **Live Model & Effort Sensing** | Reads active model and reasoning effort from the terminal TUI and automatically runs `/model <target> --reasoning=<level>` (for Codex) when needed. |
| **Quota Exhaustion Auto-Rotation** | Detects credit/quota exhaustion in agent output and rotates accounts via a configurable local rotator endpoint (`ACCOUNT_ROTATOR_ADDR` + `ACCOUNT_ROTATOR_TOKEN_FILE`). |

---

## Architecture

```mermaid
flowchart LR
    C["OpenAI Clients / Automation<br/>(Cursor / Open WebUI / sub2api / curl)"] -->|HTTP / SSE + Bearer API Key| GW["Any CLI Proxy Axum Gateway<br/>(:18789 / optional --terminal-api-listen)"]
    W["Web Console (xterm.js) /<br/>Native Desktop GUI (egui)"] <-->|REST + WebSocket| GW
    GW --> AUTH["API Key Policy<br/>& Model Allowlist"]
    AUTH --> ROUTER["Session Router &<br/>Isolation Guard<br/>(new vs continue)"]
    ROUTER -->|Linux: isolated tmux socket| LINUX["tmux PTY + TUI Driver"]
    ROUTER -->|Windows: ConPTY| WIN["ConPTY PTY + TUI Driver"]
    LINUX --> AGENT["CLI Agents<br/>(Codex / Claude / CodeBuddy / Gemini)"]
    WIN --> AGENT
```

---

## Two Ways to Use

| Binary | Mode | Best For |
| :--- | :--- | :--- |
| `any-cli-proxy` (`any-cli-proxy.exe`) | **Headless + Web UI** | Servers, Linux `systemd` services, LAN sharing (`http://<host>:18789/`) |
| `any-cli-proxy-gui` (`any-cli-proxy-gui.exe`) | **Native Desktop GUI + Web UI** | Local desktop users on Windows or Linux — embeds the API server and lets you watch terminals, test completions, copy API keys, or open the Web UI in one click |

---

## Quick Start

### Option A: One-Sentence Install via AI Agent (Recommended)

Paste this prompt directly into Claude Code, Codex, Cursor, or Antigravity:

> **Prompt:**
> `Read https://github.com/beyondcy1013/any-cli-proxy and download the matching latest Release binary (any-cli-proxy-linux-x86_64 or any-cli-proxy-windows-x86_64.exe) from https://github.com/beyondcy1013/any-cli-proxy/releases/latest, detect which CLIs are installed locally (codex, claude, codebuddy, etc.), start Any CLI Proxy on 127.0.0.1:18789, configure those backends, and verify /health and /v1/models.`

---

### Option B: One-Line Pre-built Binary Download (Linux & Windows)

Grab the latest binaries from [**GitHub Releases**](https://github.com/beyondcy1013/any-cli-proxy/releases):

- **Linux**: `any-cli-proxy-linux-x86_64` (Web/Server) · `any-cli-proxy-gui-linux-x86_64` (Desktop GUI)
- **Windows**: `any-cli-proxy-windows-x86_64.exe` (Web/Server) · `any-cli-proxy-gui-windows-x86_64.exe` (Desktop GUI)

```bash
# Linux one-line download & launch
curl -fsSL https://github.com/beyondcy1013/any-cli-proxy/releases/latest/download/any-cli-proxy-linux-x86_64 -o any-cli-proxy && chmod +x any-cli-proxy && ./any-cli-proxy --host 127.0.0.1 --port 18789 --open
```

```powershell
# Windows PowerShell one-line download & launch (no tmux needed)
irm https://github.com/beyondcy1013/any-cli-proxy/releases/latest/download/any-cli-proxy-windows-x86_64.exe -OutFile any-cli-proxy.exe; .\any-cli-proxy.exe --open
```

On Windows, you can also download and double-click `any-cli-proxy-gui-windows-x86_64.exe` for the native desktop app (no `tmux` needed).

> **Linux prerequisite**: `tmux` installed (`sudo apt install tmux` / `sudo dnf install tmux`).

---

### Option C: Local npm Wrapper Package

A Node.js wrapper package is included in [`npm/`](npm/README.md) for local installation (not yet published on npmjs):

```bash
cd npm && npm install -g .
any-cli-proxy --host 127.0.0.1 --port 18789 --open
```

See [`npm/README.md`](npm/README.md) for custom binary paths (`ANY_CLI_PROXY_BIN`) and offline install options.

---

### Option D: Build from Source

Requires Rust toolchain (edition 2024):

```bash
git clone https://github.com/beyondcy1013/any-cli-proxy.git
cd any-cli-proxy

# Build headless/Web binary only
cargo build --release

# Build both Web binary and Native Desktop GUI binary
cargo build --release --features gui
```

---

### Option D: Install as a Linux `systemd` Service

Use the provided template [`deploy/any-cli-proxy.service.example`](deploy/any-cli-proxy.service.example):

```bash
sudo mkdir -p /opt/any-cli-proxy /var/lib/any-cli-proxy
sudo cp target/release/any-cli-proxy /opt/any-cli-proxy/any-cli-proxy
sudo cp deploy/any-cli-proxy.service.example /etc/systemd/system/any-cli-proxy.service
sudo systemctl daemon-reload
sudo systemctl enable --now any-cli-proxy
```

---

## OpenAI API Endpoints

| Method | Path | Description |
| :--- | :--- | :--- |
| `GET` | `/v1/models` (or `/models`) | List models permitted for the caller's API key |
| `GET` | `/v1/models/{id}` (or `/models/{id}`) | Retrieve a single model by ID, alias, or upstream model |
| `POST` | `/v1/chat/completions` (or `/chat/completions`) | OpenAI Chat Completions (`stream`, `stream_options.include_usage`, `reasoning_effort`) |
| `POST` | `/v1/responses` (or `/responses`) | OpenAI Responses API (`previous_response_id`, `reasoning.effort`, 9-event lifecycle SSE) |
| `GET` | `/health` | Health check (`{"ok":true,"service":"any-cli-proxy"}`) |

When starting with an empty config, `any-cli-proxy` generates a local API key printed to stdout/logs and stored in `<data-dir>/config.json` (and visible in the Web UI / Desktop GUI).

### Example: Chat Completions (with `reasoning_effort`)

```bash
curl http://127.0.0.1:18789/v1/chat/completions \
  -H "Authorization: Bearer YOUR_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "gpt-5.6-sol",
    "reasoning_effort": "low",
    "messages": [
      {"role": "user", "content": "Explain Rust ownership in two sentences."}
    ]
  }'
```

### Example: Multi-Turn Isolation via Responses API

```bash
# Turn 1 -> x-any-cli-proxy-turn-mode: new
curl -s http://127.0.0.1:18789/v1/responses \
  -H "Authorization: Bearer YOUR_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model":"gpt-5.6-sol","reasoning":{"effort":"low"},"input":"Remember code ALPHA-42"}'

# Turn 2 -> pass previous_response_id -> x-any-cli-proxy-turn-mode: continue
curl -s http://127.0.0.1:18789/v1/responses \
  -H "Authorization: Bearer YOUR_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model":"gpt-5.6-sol","previous_response_id":"resp_...","input":"What code did I ask you to remember?"}'
```

### Response Observability Headers

- `x-any-cli-proxy-session-id` — terminal session ID that served the turn
- `x-any-cli-proxy-turn-mode` — `new` or `continue`
- `x-any-cli-proxy-detected-model` — live model sensed from the agent TUI/process
- `x-any-cli-proxy-requested-effort` / `x-any-cli-proxy-detected-effort` — requested vs active reasoning effort
- `x-any-cli-proxy-model-switched` — target model if `/model` auto-switch occurred
- `x-any-cli-proxy-account-rotated` — rotated account label if quota exhaustion triggered rotation

---

## Terminal Message Read/Send API (`/api/terminals`)

Address terminals by stable 1-based **index** (`1`, `#1`), **name** (`coder-1`), or **session id** (`s...`). You can also bind a separate listener via `--terminal-api-listen 127.0.0.1:18790`.

```bash
# List terminals (includes index, id, name, output_seq, detected_agent, detected_model)
curl http://127.0.0.1:18789/api/terminals

# Send text to terminal #1
curl -X POST http://127.0.0.1:18789/api/terminals/1/send \
  -H "Content-Type: application/json" \
  -d '{"message":"echo hello","send_enter":true}'

# Send message by terminal name and wait for the agent reply
curl -X POST http://127.0.0.1:18789/api/terminals/send \
  -H "Content-Type: application/json" \
  -d '{"name":"coder-1","message":"Summarize progress","wait_reply":true}'

# Read terminal output (supports ?lines=, ?tail=, ?since_seq= incremental delta)
curl "http://127.0.0.1:18789/api/terminals/1/messages?lines=100"

# Rename terminal
curl -X PATCH http://127.0.0.1:18789/api/terminals/1 \
  -H "Content-Type: application/json" \
  -d '{"name":"coder-1"}'
```

---

## Configuration & CLI Options

Environment variables use `ANY_CLI_PROXY_*` (with automatic fallback to legacy `GEMINI_PROXY_*` names):

| Flag | Default | Env Var | Description |
| :--- | :--- | :--- | :--- |
| `--host` | `0.0.0.0` | `ANY_CLI_PROXY_HOST` | Bind host (`127.0.0.1` for local only) |
| `--port` | `8787` | `ANY_CLI_PROXY_PORT` | Main HTTP & WebSocket port |
| `--terminal-api-listen` | *(none)* | `ANY_CLI_PROXY_TERMINAL_API_LISTEN` | Optional dedicated bind address (`HOST:PORT`) for `/api/terminals` |
| `--terminal-api-auth` | `false` | `ANY_CLI_PROXY_TERMINAL_API_AUTH` | Require API key on `/api/terminals*` |
| `--data-dir` | `./data` | `ANY_CLI_PROXY_DATA_DIR` | Directory for `config.json` and `sessions.json` |
| `--config` | `<data-dir>/config.json` | `ANY_CLI_PROXY_CONFIG` | Config JSON path |
| `--idle-quiesce-ms` | `1500` | `ANY_CLI_PROXY_IDLE_QUIESCE_MS` | Idle settle window before finalizing pane reply |
| `--timeout-secs` | `180` | `ANY_CLI_PROXY_TIMEOUT_SECS` | Default turn timeout in seconds |
| `--open` | `false` | `ANY_CLI_PROXY_OPEN_BROWSER` | Open the Web UI in your default browser on startup |

---

## Community

This project recognizes and supports the open-source spirit of the [LINUX DO](https://linux.do/) community.

---

## License

MIT — see [LICENSE](LICENSE).
