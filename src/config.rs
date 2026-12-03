use std::{
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::RwLock,
};

use anyhow::{Context, Result};
use axum::http::HeaderMap;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::terminal::session::AgentKind;

pub const DEFAULT_DEMO_API_KEY: &str = "gp-demo-key";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyPolicy {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_key_name")]
    pub name: String,
    #[serde(default)]
    pub key: String,
    #[serde(default = "default_wildcard_models")]
    pub allowed_models: Vec<String>,
}

fn default_key_name() -> String {
    "default".to_string()
}

fn default_wildcard_models() -> Vec<String> {
    vec!["*".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum ApiKeyEntry {
    Policy(ApiKeyPolicy),
    Raw(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSpec {
    pub id: String,
    #[serde(default)]
    pub upstream_provider: Option<String>,
    #[serde(default)]
    pub agent_kind: AgentKind,
    #[serde(default)]
    pub upstream_model: Option<String>,
    #[serde(default)]
    pub switch_model_command: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub launch_command: String,
    #[serde(default = "default_model_cwd")]
    pub cwd: PathBuf,
    #[serde(default)]
    pub use_markers: bool,
    #[serde(default = "default_max_sessions")]
    pub max_sessions: usize,
    #[serde(default = "default_idle_ttl_secs")]
    pub idle_ttl_secs: u64,
    #[serde(default = "default_startup_settle_ms")]
    pub startup_settle_ms: u64,
}

fn default_model_cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn default_max_sessions() -> usize {
    4
}

fn default_idle_ttl_secs() -> u64 {
    1800
}

fn default_startup_settle_ms() -> u64 {
    600
}

#[derive(Debug, Clone)]
pub struct AuthenticatedKey {
    pub id: String,
    pub name: String,
    pub allowed_models: Vec<String>,
}

impl AuthenticatedKey {
    pub fn can_access_model(&self, model: &str) -> bool {
        if self.allowed_models.is_empty() {
            return true;
        }
        self.allowed_models
            .iter()
            .any(|allowed| allowed == "*" || allowed == model)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedConfigFile {
    api_keys: Vec<ApiKeyEntry>,
    #[serde(default)]
    models: Vec<ModelSpec>,
    #[serde(default = "default_timeout_secs")]
    request_timeout_secs: u64,
    #[serde(default = "default_idle_quiesce_ms")]
    idle_quiesce_ms: u64,
    #[serde(default)]
    default_session_id: Option<String>,
    #[serde(default)]
    terminal_api_listen: Option<String>,
    #[serde(default)]
    terminal_api_require_auth: bool,
}

#[derive(Debug, Clone, Serialize)]
struct NormalizedConfigFile {
    api_keys: Vec<ApiKeyPolicy>,
    models: Vec<ModelSpec>,
    request_timeout_secs: u64,
    idle_quiesce_ms: u64,
    default_session_id: Option<String>,
    terminal_api_listen: Option<String>,
    terminal_api_require_auth: bool,
}

fn default_timeout_secs() -> u64 {
    180
}

fn default_idle_quiesce_ms() -> u64 {
    1500
}

pub struct AppConfig {
    pub listen_addr: SocketAddr,
    pub terminal_api_listen_addr: Option<SocketAddr>,
    pub terminal_api_require_auth: bool,
    pub data_dir: PathBuf,
    pub config_path: PathBuf,
    api_keys: RwLock<Vec<ApiKeyPolicy>>,
    models: RwLock<Vec<ModelSpec>>,
    pub request_timeout_secs: u64,
    pub idle_quiesce_ms: u64,
    pub default_session_id: Option<String>,
    pub open_browser: bool,
}

#[derive(Debug, Default)]
struct CliOverrides {
    host: Option<String>,
    port: Option<u16>,
    terminal_api_listen: Option<String>,
    terminal_api_require_auth: Option<bool>,
    api_key: Option<String>,
    data_dir: Option<PathBuf>,
    config_path: Option<PathBuf>,
    request_timeout_secs: Option<u64>,
    idle_quiesce_ms: Option<u64>,
    open_browser: bool,
}

fn env_var_compat(primary: &str, legacy: &str) -> Option<String> {
    std::env::var(primary)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var(legacy).ok().filter(|v| !v.trim().is_empty()))
}

fn env_var_os_compat(primary: &str, legacy: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(primary)
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os(legacy).filter(|v| !v.is_empty()))
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let cli = parse_cli_args()?;

        let data_dir = cli
            .data_dir
            .or_else(|| env_var_os_compat("ANY_CLI_PROXY_DATA_DIR", "GEMINI_PROXY_DATA_DIR").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("data"));
        fs::create_dir_all(&data_dir)
            .with_context(|| format!("failed to create data directory {}", data_dir.display()))?;

        let config_path = cli
            .config_path
            .or_else(|| env_var_os_compat("ANY_CLI_PROXY_CONFIG", "GEMINI_PROXY_CONFIG").map(PathBuf::from))
            .unwrap_or_else(|| data_dir.join("config.json"));

        let persisted = if config_path.is_file() {
            let raw = fs::read_to_string(&config_path)
                .with_context(|| format!("failed to read {}", config_path.display()))?;
            serde_json::from_str::<PersistedConfigFile>(&raw)
                .with_context(|| format!("failed to parse {}", config_path.display()))?
        } else {
            PersistedConfigFile {
                api_keys: Vec::new(),
                models: Vec::new(),
                request_timeout_secs: default_timeout_secs(),
                idle_quiesce_ms: default_idle_quiesce_ms(),
                default_session_id: None,
                terminal_api_listen: None,
                terminal_api_require_auth: false,
            }
        };

        let mut policies: Vec<ApiKeyPolicy> = persisted
            .api_keys
            .into_iter()
            .filter_map(|entry| match entry {
                ApiKeyEntry::Policy(mut p) => {
                    let trimmed = p.key.trim().to_string();
                    if trimmed.is_empty() {
                        return None;
                    }
                    p.key = trimmed;
                    if p.id.trim().is_empty() {
                        p.id = derive_key_id(&p.key);
                    }
                    if p.name.trim().is_empty() {
                        p.name = p.id.clone();
                    }
                    Some(p)
                }
                ApiKeyEntry::Raw(raw) => {
                    let trimmed = raw.trim().to_string();
                    if trimmed.is_empty() {
                        return None;
                    }
                    Some(ApiKeyPolicy {
                        id: derive_key_id(&trimmed),
                        name: "default".to_string(),
                        key: trimmed,
                        allowed_models: default_wildcard_models(),
                    })
                }
            })
            .collect();

        let env_api_key = env_var_compat("ANY_CLI_PROXY_API_KEY", "GEMINI_PROXY_API_KEY")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let override_api_key = cli.api_key.or(env_api_key);
        let mut should_save = !config_path.exists();

        if let Some(key) = override_api_key {
            if !policies.iter().any(|existing| existing.key == key) {
                policies.insert(
                    0,
                    ApiKeyPolicy {
                        id: derive_key_id(&key),
                        name: "cli-primary".to_string(),
                        key,
                        allowed_models: default_wildcard_models(),
                    },
                );
                should_save = true;
            }
        }

        if policies.is_empty() {
            policies.push(default_demo_policy());
            should_save = true;
        }

        let request_timeout_secs = cli
            .request_timeout_secs
            .or_else(|| {
                env_var_compat("ANY_CLI_PROXY_TIMEOUT_SECS", "GEMINI_PROXY_TIMEOUT_SECS")
                    .and_then(|v| v.parse().ok())
            })
            .unwrap_or(persisted.request_timeout_secs)
            .max(5);

        let idle_quiesce_ms = cli
            .idle_quiesce_ms
            .or_else(|| {
                env_var_compat("ANY_CLI_PROXY_IDLE_QUIESCE_MS", "GEMINI_PROXY_IDLE_QUIESCE_MS")
                    .and_then(|v| v.parse().ok())
            })
            .unwrap_or(persisted.idle_quiesce_ms)
            .max(200);

        let mut models = persisted.models;
        for m in &mut models {
            normalize_model_spec(m);
        }

        let terminal_api_listen_raw = cli
            .terminal_api_listen
            .or_else(|| {
                env_var_compat(
                    "ANY_CLI_PROXY_TERMINAL_API_LISTEN",
                    "GEMINI_PROXY_TERMINAL_API_LISTEN",
                )
            })
            .or_else(|| persisted.terminal_api_listen.clone())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let terminal_api_listen_addr = terminal_api_listen_raw
            .as_deref()
            .map(|raw| {
                raw.parse::<SocketAddr>().with_context(|| {
                    format!("invalid terminal_api_listen address {raw}")
                })
            })
            .transpose()?;

        let env_terminal_auth = env_var_compat(
            "ANY_CLI_PROXY_TERMINAL_API_AUTH",
            "GEMINI_PROXY_TERMINAL_API_AUTH",
        )
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes"));

        let terminal_api_require_auth = cli
            .terminal_api_require_auth
            .or(env_terminal_auth)
            .unwrap_or(persisted.terminal_api_require_auth);

        if should_save {
            save_normalized_config(
                &config_path,
                &NormalizedConfigFile {
                    api_keys: policies.clone(),
                    models: models.clone(),
                    request_timeout_secs,
                    idle_quiesce_ms,
                    default_session_id: persisted.default_session_id.clone(),
                    terminal_api_listen: terminal_api_listen_addr.map(|a| a.to_string()),
                    terminal_api_require_auth,
                },
            )?;
        }

        let host = cli
            .host
            .or_else(|| env_var_compat("ANY_CLI_PROXY_HOST", "GEMINI_PROXY_HOST"))
            .unwrap_or_else(|| "0.0.0.0".to_string());

        let port = cli
            .port
            .or_else(|| {
                env_var_compat("ANY_CLI_PROXY_PORT", "GEMINI_PROXY_PORT")
                    .and_then(|v| v.parse().ok())
            })
            .unwrap_or(8787);

        let listen_addr: SocketAddr = format!("{host}:{port}")
            .parse()
            .with_context(|| format!("invalid listen address {host}:{port}"))?;

        let open_browser = cli.open_browser
            || matches!(
                env_var_compat("ANY_CLI_PROXY_OPEN_BROWSER", "GEMINI_PROXY_OPEN_BROWSER")
                    .as_deref()
                    .map(str::trim),
                Some("1" | "true" | "yes")
            );

        Ok(Self {
            listen_addr,
            terminal_api_listen_addr,
            terminal_api_require_auth,
            data_dir,
            config_path,
            api_keys: RwLock::new(policies),
            models: RwLock::new(models),
            request_timeout_secs,
            idle_quiesce_ms,
            default_session_id: persisted.default_session_id,
            open_browser,
        })
    }

    pub fn authenticate_headers(&self, headers: &HeaderMap) -> Option<AuthenticatedKey> {
        let candidate = extract_api_key_from_headers(headers)?;
        let guard = self.api_keys.read().ok()?;
        authenticate_against_policies(&guard, candidate)
    }

    pub fn primary_api_key_secret(&self) -> Option<String> {
        self.api_keys
            .read()
            .ok()?
            .first()
            .map(|p| p.key.clone())
    }

    pub fn primary_api_key_masked(&self) -> String {
        self.api_keys
            .read()
            .ok()
            .and_then(|g| g.first().map(|p| mask_key(&p.key)))
            .unwrap_or_default()
    }

    pub fn api_key_count(&self) -> usize {
        self.api_keys.read().map(|g| g.len()).unwrap_or(0)
    }

    pub fn list_api_keys(&self) -> Vec<serde_json::Value> {
        self.api_keys
            .read()
            .map(|g| {
                g.iter()
                    .map(|p| {
                        serde_json::json!({
                            "id": p.id,
                            "name": p.name,
                            "key": p.key,
                            "key_masked": mask_key(&p.key),
                            "allowed_models": p.allowed_models,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn api_key_summaries(&self) -> Vec<serde_json::Value> {
        self.api_keys
            .read()
            .map(|g| {
                g.iter()
                    .map(|p| {
                        serde_json::json!({
                            "id": p.id,
                            "name": p.name,
                            "key_masked": mask_key(&p.key),
                            "allowed_models": p.allowed_models,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn list_models(&self) -> Vec<ModelSpec> {
        self.models
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn find_model(&self, id: &str) -> Option<ModelSpec> {
        let target = id.trim();
        if target.is_empty() {
            return None;
        }
        let guard = self.models.read().ok()?;
        guard
            .iter()
            .find(|m| m.id == target)
            .or_else(|| guard.iter().find(|m| m.aliases.iter().any(|a| a == target)))
            .or_else(|| {
                guard
                    .iter()
                    .find(|m| m.upstream_model.as_deref() == Some(target))
            })
            .or_else(|| guard.iter().find(|m| m.id.eq_ignore_ascii_case(target)))
            .or_else(|| {
                guard
                    .iter()
                    .find(|m| m.aliases.iter().any(|a| a.eq_ignore_ascii_case(target)))
            })
            .or_else(|| {
                guard.iter().find(|m| {
                    m.upstream_model
                        .as_deref()
                        .is_some_and(|u| u.eq_ignore_ascii_case(target))
                })
            })
            .cloned()
    }

    pub fn upsert_model(&self, mut spec: ModelSpec) -> Result<ModelSpec> {
        normalize_model_spec(&mut spec);
        anyhow::ensure!(!spec.id.is_empty(), "model id must not be empty");
        anyhow::ensure!(
            !spec.launch_command.is_empty(),
            "launch_command must not be empty"
        );

        {
            let mut guard = self
                .models
                .write()
                .map_err(|_| anyhow::anyhow!("models lock poisoned"))?;
            if let Some(existing) = guard.iter_mut().find(|m| m.id == spec.id) {
                *existing = spec.clone();
            } else {
                guard.push(spec.clone());
            }
        }
        self.persist()?;
        Ok(spec)
    }

    pub fn delete_model(&self, id: &str) -> Result<bool> {
        let removed = {
            let mut guard = self
                .models
                .write()
                .map_err(|_| anyhow::anyhow!("models lock poisoned"))?;
            let before = guard.len();
            guard.retain(|m| m.id != id);
            guard.len() < before
        };
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    pub fn upsert_api_key_policy(&self, mut policy: ApiKeyPolicy) -> Result<ApiKeyPolicy> {
        policy.key = policy.key.trim().to_string();
        if policy.key.is_empty() {
            policy.key = generate_api_key();
        }
        if policy.id.trim().is_empty() {
            policy.id = derive_key_id(&policy.key);
        }
        if policy.name.trim().is_empty() {
            policy.name = policy.id.clone();
        }
        if policy.allowed_models.is_empty() {
            policy.allowed_models = default_wildcard_models();
        }
        {
            let mut guard = self
                .api_keys
                .write()
                .map_err(|_| anyhow::anyhow!("api_keys lock poisoned"))?;
            if let Some(existing) = guard.iter_mut().find(|p| p.id == policy.id || p.key == policy.key) {
                *existing = policy.clone();
            } else {
                guard.push(policy.clone());
            }
        }
        self.persist()?;
        Ok(policy)
    }

    pub fn delete_api_key_policy(&self, id: &str) -> Result<bool> {
        let removed = {
            let mut guard = self
                .api_keys
                .write()
                .map_err(|_| anyhow::anyhow!("api_keys lock poisoned"))?;
            let exists = guard.iter().any(|p| p.id == id);
            if !exists {
                return Ok(false);
            }
            anyhow::ensure!(guard.len() > 1, "cannot delete the last API key");
            let before = guard.len();
            guard.retain(|p| p.id != id);
            guard.len() < before
        };
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    fn persist(&self) -> Result<()> {
        let api_keys = self
            .api_keys
            .read()
            .map_err(|_| anyhow::anyhow!("api_keys lock poisoned"))?
            .clone();
        let models = self
            .models
            .read()
            .map_err(|_| anyhow::anyhow!("models lock poisoned"))?
            .clone();
        save_normalized_config(
            &self.config_path,
            &NormalizedConfigFile {
                api_keys,
                models,
                request_timeout_secs: self.request_timeout_secs,
                idle_quiesce_ms: self.idle_quiesce_ms,
                default_session_id: self.default_session_id.clone(),
                terminal_api_listen: self.terminal_api_listen_addr.map(|a| a.to_string()),
                terminal_api_require_auth: self.terminal_api_require_auth,
            },
        )
    }
}

pub fn normalize_model_spec(spec: &mut ModelSpec) {
    spec.id = spec.id.trim().to_string();
    spec.launch_command = spec.launch_command.trim().to_string();
    spec.upstream_provider = spec
        .upstream_provider
        .take()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    spec.upstream_model = spec
        .upstream_model
        .take()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    spec.switch_model_command = spec
        .switch_model_command
        .take()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if spec.upstream_model.is_none() {
        spec.upstream_model = spec
            .switch_model_command
            .as_deref()
            .and_then(infer_model_from_switch_command);
    }

    let mut deduped_aliases = Vec::with_capacity(spec.aliases.len());
    for raw in spec.aliases.drain(..) {
        let trimmed = raw.trim().to_string();
        if !trimmed.is_empty() && trimmed != spec.id && !deduped_aliases.contains(&trimmed) {
            deduped_aliases.push(trimmed);
        }
    }
    spec.aliases = deduped_aliases;
    spec.max_sessions = spec.max_sessions.max(1);
    spec.idle_ttl_secs = spec.idle_ttl_secs.max(30);
}

pub fn infer_model_from_switch_command(cmd: &str) -> Option<String> {
    let trimmed = cmd.trim();
    let rest = trimmed
        .strip_prefix("/model ")
        .or_else(|| trimmed.strip_prefix("/MODEL "))
        .or_else(|| trimmed.strip_prefix("/m "))
        .or_else(|| trimmed.strip_prefix("/M "))?
        .trim();
    let token = rest.split_whitespace().next()?.trim();
    if token.is_empty() || token.contains("{model}") {
        return None;
    }
    Some(token.to_string())
}

pub fn default_demo_policy() -> ApiKeyPolicy {
    ApiKeyPolicy {
        id: derive_key_id(DEFAULT_DEMO_API_KEY),
        name: "demo".to_string(),
        key: DEFAULT_DEMO_API_KEY.to_string(),
        allowed_models: default_wildcard_models(),
    }
}

pub fn derive_key_id(key: &str) -> String {
    let digest = Sha256::digest(key.as_bytes());
    let hex = hex::encode(digest);
    format!("key_{}", &hex[..8])
}

pub fn extract_api_key_from_headers(headers: &HeaderMap) -> Option<&str> {
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        let trimmed = auth.trim();
        if let Some((scheme, token)) = trimmed.split_once(' ') {
            if scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty() {
                return Some(token.trim());
            }
        }
    }
    if let Some(x_key) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        let trimmed = x_key.trim();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    None
}

pub fn authenticate_against_policies(
    policies: &[ApiKeyPolicy],
    candidate: &str,
) -> Option<AuthenticatedKey> {
    let candidate_bytes = candidate.as_bytes();
    let mut matched_idx = None;
    for (idx, policy) in policies.iter().enumerate() {
        let key_bytes = policy.key.as_bytes();
        if key_bytes.len() == candidate_bytes.len() && bool::from(key_bytes.ct_eq(candidate_bytes))
        {
            matched_idx = Some(idx);
        }
    }
    matched_idx.map(|idx| {
        let p = &policies[idx];
        AuthenticatedKey {
            id: p.id.clone(),
            name: p.name.clone(),
            allowed_models: p.allowed_models.clone(),
        }
    })
}

pub fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "*".repeat(chars.len());
    }
    let prefix: String = chars[..5].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}...{suffix}")
}

fn generate_api_key() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    let mut out = String::from("gp-");
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn save_normalized_config(path: &Path, config: &NormalizedConfigFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(config)?;
    fs::write(path, json).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

fn parse_cli_args() -> Result<CliOverrides> {
    let mut out = CliOverrides::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--host" => {
                out.host = Some(args.next().context("--host requires a value")?);
            }
            "--port" => {
                let val = args.next().context("--port requires a value")?;
                out.port = Some(val.parse().context("--port must be a u16")?);
            }
            "--terminal-api-listen" => {
                out.terminal_api_listen = Some(
                    args.next()
                        .context("--terminal-api-listen requires a value (HOST:PORT)")?,
                );
            }
            "--terminal-api-auth" => {
                out.terminal_api_require_auth = Some(true);
            }
            "--api-key" => {
                out.api_key = Some(args.next().context("--api-key requires a value")?);
            }
            "--data-dir" => {
                out.data_dir = Some(PathBuf::from(
                    args.next().context("--data-dir requires a value")?,
                ));
            }
            "--config" => {
                out.config_path = Some(PathBuf::from(
                    args.next().context("--config requires a value")?,
                ));
            }
            "--timeout-secs" => {
                let val = args.next().context("--timeout-secs requires a value")?;
                out.request_timeout_secs = Some(val.parse().context("--timeout-secs must be u64")?);
            }
            "--idle-quiesce-ms" => {
                let val = args.next().context("--idle-quiesce-ms requires a value")?;
                out.idle_quiesce_ms = Some(val.parse().context("--idle-quiesce-ms must be u64")?);
            }
            "--open" => {
                out.open_browser = true;
            }
            "--help" | "-h" => {
                println!(
                    "any-cli-proxy\n\n\
                     Options:\n\
                       --host <HOST>                 Bind host (default 0.0.0.0)\n\
                       --port <PORT>                 Bind port (default 8787)\n\
                       --terminal-api-listen <ADDR>  Optional dedicated listen addr for /api/terminals (HOST:PORT)\n\
                       --terminal-api-auth           Require API key on /api/terminals endpoints\n\
                       --api-key <KEY>               API key for /v1/* endpoints\n\
                       --data-dir <DIR>              Data directory (default ./data)\n\
                       --config <FILE>               Config JSON path\n\
                       --timeout-secs <SECS>         Default agent turn timeout (default 180)\n\
                       --idle-quiesce-ms <MS>        Idle settle window in ms (default 1500)\n\
                       --open                        Open Web UI in default browser on startup"
                );
                std::process::exit(0);
            }
            other => {
                anyhow::bail!("unknown CLI argument: {other}");
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn extracts_bearer_and_x_api_key_headers() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "authorization",
            HeaderValue::from_static("Bearer gp-secret-123"),
        );
        assert_eq!(extract_api_key_from_headers(&headers), Some("gp-secret-123"));

        let mut x_headers = HeaderMap::new();
        x_headers.insert("x-api-key", HeaderValue::from_static("gp-x-456"));
        assert_eq!(extract_api_key_from_headers(&x_headers), Some("gp-x-456"));
    }

    #[test]
    fn authenticates_policies_and_enforces_model_allowlist() {
        let policies = vec![
            ApiKeyPolicy {
                id: derive_key_id("gp-alpha"),
                name: "alpha".into(),
                key: "gp-alpha".into(),
                allowed_models: vec!["model-a".into()],
            },
            ApiKeyPolicy {
                id: derive_key_id("gp-admin"),
                name: "admin".into(),
                key: "gp-admin".into(),
                allowed_models: vec!["*".into()],
            },
        ];

        let auth_a = authenticate_against_policies(&policies, "gp-alpha").unwrap();
        assert!(auth_a.can_access_model("model-a"));
        assert!(!auth_a.can_access_model("model-b"));

        let auth_admin = authenticate_against_policies(&policies, "gp-admin").unwrap();
        assert!(auth_admin.can_access_model("model-a"));
        assert!(auth_admin.can_access_model("model-b"));

        assert!(authenticate_against_policies(&policies, "gp-wrong").is_none());
    }

    #[test]
    fn infers_upstream_model_and_deserializes_legacy_model_spec() {
        assert_eq!(
            infer_model_from_switch_command("/model gpt-5.6-sol").as_deref(),
            Some("gpt-5.6-sol")
        );
        assert_eq!(
            infer_model_from_switch_command("  /MODEL   claude-sonnet-4-6  ").as_deref(),
            Some("claude-sonnet-4-6")
        );
        assert_eq!(infer_model_from_switch_command("/model {model}"), None);

        let legacy_json = r#"{"id":"legacy","launch_command":"codex"}"#;
        let parsed: ModelSpec = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.id, "legacy");
        assert!(parsed.switch_model_command.is_none());

        let modern_json = r#"{"id":"gpt-5.6","agent_kind":"codex","launch_command":"codex","switch_model_command":"/model gpt-5.6-sol"}"#;
        let parsed_modern: ModelSpec = serde_json::from_str(modern_json).unwrap();
        assert_eq!(
            parsed_modern.switch_model_command.as_deref(),
            Some("/model gpt-5.6-sol")
        );
    }

    #[test]
    fn normalizes_provider_aliases_and_matches_by_alias() {
        let mut spec: ModelSpec = serde_json::from_str(
            r#"{
                "id": " gpt-5.6 ",
                "upstream_provider": " OpenAI ",
                "agent_kind": "codex",
                "launch_command": " codex ",
                "switch_model_command": "/model gpt-5.6-sol",
                "aliases": [" gpt-5.6-pro ", "gpt-5.6", "", "gpt-5.6-pro", "gpt-4o"]
            }"#,
        )
        .unwrap();
        normalize_model_spec(&mut spec);
        assert_eq!(spec.id, "gpt-5.6");
        assert_eq!(spec.upstream_provider.as_deref(), Some("openai"));
        assert_eq!(spec.upstream_model.as_deref(), Some("gpt-5.6-sol"));
        assert_eq!(
            spec.aliases,
            vec!["gpt-5.6-pro".to_string(), "gpt-4o".to_string()]
        );
        assert!(spec.aliases.iter().any(|a| a == "gpt-5.6-pro"));
    }

    #[test]
    fn seeds_demo_key_and_supports_list_and_delete_guard() {
        let demo = default_demo_policy();
        assert_eq!(demo.name, "demo");
        assert_eq!(demo.key, DEFAULT_DEMO_API_KEY);
        assert_eq!(demo.allowed_models, vec!["*".to_string()]);

        let temp_path = std::env::temp_dir().join(format!(
            "gemini_proxy_cfg_test_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&temp_path);
        let cfg = AppConfig {
            listen_addr: "127.0.0.1:18789".parse().unwrap(),
            terminal_api_listen_addr: None,
            terminal_api_require_auth: false,
            config_path: temp_path.clone(),
            data_dir: std::env::temp_dir(),
            api_keys: RwLock::new(vec![demo.clone()]),
            models: RwLock::new(Vec::new()),
            request_timeout_secs: 180,
            idle_quiesce_ms: 1200,
            default_session_id: None,
            open_browser: false,
        };
        assert_eq!(cfg.list_api_keys().len(), 1);
        assert!(cfg.delete_api_key_policy(&demo.id).is_err());

        let added = cfg
            .upsert_api_key_policy(ApiKeyPolicy {
                id: String::new(),
                name: "extra".into(),
                key: String::new(),
                allowed_models: vec!["*".into()],
            })
            .unwrap();
        assert!(added.key.starts_with("gp-"));
        assert_eq!(cfg.list_api_keys().len(), 2);
        assert!(cfg.delete_api_key_policy(&added.id).unwrap());
        assert_eq!(cfg.list_api_keys().len(), 1);
        let _ = fs::remove_file(&temp_path);
    }

    #[test]
    fn find_model_matches_id_alias_upstream_and_case_insensitive() {
        let mut gpt = ModelSpec {
            id: "gpt-5.6".into(),
            aliases: vec!["gpt-5.6-pro".into()],
            upstream_provider: Some("openai".into()),
            agent_kind: AgentKind::Codex,
            upstream_model: Some("gpt-5.6-sol".into()),
            switch_model_command: Some("/model gpt-5.6-sol".into()),
            launch_command: "codex".into(),
            cwd: std::env::temp_dir(),
            use_markers: false,
            startup_settle_ms: 1500,
            max_sessions: 4,
            idle_ttl_secs: 1800,
        };
        normalize_model_spec(&mut gpt);

        let temp_path = std::env::temp_dir().join(format!(
            "gemini_proxy_find_model_test_{}.json",
            std::process::id()
        ));
        let cfg = AppConfig {
            listen_addr: "127.0.0.1:18789".parse().unwrap(),
            terminal_api_listen_addr: None,
            terminal_api_require_auth: false,
            config_path: temp_path,
            data_dir: std::env::temp_dir(),
            api_keys: RwLock::new(vec![default_demo_policy()]),
            models: RwLock::new(vec![gpt]),
            request_timeout_secs: 180,
            idle_quiesce_ms: 1200,
            default_session_id: None,
            open_browser: false,
        };

        assert_eq!(cfg.find_model("gpt-5.6").unwrap().id, "gpt-5.6");
        assert_eq!(cfg.find_model("gpt-5.6-pro").unwrap().id, "gpt-5.6");
        assert_eq!(cfg.find_model("gpt-5.6-sol").unwrap().id, "gpt-5.6");
        assert_eq!(cfg.find_model("GPT-5.6-SOL").unwrap().id, "gpt-5.6");
        assert!(cfg.find_model("nonexistent-model").is_none());

        let exact_sol = ModelSpec {
            id: "gpt-5.6-sol".into(),
            aliases: Vec::new(),
            upstream_provider: Some("openai".into()),
            agent_kind: AgentKind::Codex,
            upstream_model: Some("gpt-5.6-sol".into()),
            switch_model_command: None,
            launch_command: "codex".into(),
            cwd: std::env::temp_dir(),
            use_markers: false,
            startup_settle_ms: 1500,
            max_sessions: 2,
            idle_ttl_secs: 1800,
        };
        cfg.models.write().unwrap().push(exact_sol);
        assert_eq!(cfg.find_model("gpt-5.6-sol").unwrap().id, "gpt-5.6-sol");
    }
}
