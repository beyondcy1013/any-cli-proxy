# any-cli-proxy

Turn any CLI AI agent (**Codex CLI**, **Claude Code**, **CodeBuddy**, **Gemini CLI**) running in `tmux` (Linux) or native `ConPTY` (Windows) into a standard **OpenAI-compatible LLM API** & **Terminal Message Gateway**.

## Install

```bash
npm install -g any-cli-proxy
```

Or run directly with `npx`:

```bash
npx any-cli-proxy --host 0.0.0.0 --port 18789 --open
```

Launch the optional desktop GUI:

```bash
any-cli-proxy-gui
```

## Why Any CLI Proxy?

- **100% Native & Ban-Safe**: Runs the official unmodified CLI (`codex`, `claude`, `codebuddy`, `agy`) in a real OS PTY (`tmux` / `ConPTY`) and only reads/writes standard terminal I/O — zero reverse-engineering, zero TLS/header spoofing, zero credential extraction, suitable for high-security and compliance-sensitive environments.
- **OpenAI API Parity**: `/v1/models`, `/v1/models/{id}`, `/v1/chat/completions` (`stream`, `stream_options.include_usage`, `reasoning_effort`), and `/v1/responses` (`previous_response_id`, `reasoning.effort`, 9-event lifecycle SSE).
- **Terminal Message Read/Send API**: `/api/terminals` REST endpoints (with optional `--terminal-api-listen HOST:PORT`) to address terminals by 1-based `#index`, `name`, or `id`.
- **Cross-Platform**: `tmux` on Linux; native Windows `ConPTY` (no `tmux` required).

## Custom Binary / Offline Install

- Skip download during install: `ANY_CLI_PROXY_SKIP_DOWNLOAD=1 npm install -g any-cli-proxy`
- Mirror URL override: `ANY_CLI_PROXY_DOWNLOAD_BASE_URL=https://...`
- Point directly to a local Rust binary: `ANY_CLI_PROXY_BIN=/path/to/any-cli-proxy`

Full documentation: <https://github.com/beyondcy1013/any-cli-proxy>
