(() => {
  const sessionListEl = document.getElementById('session-list');
  const modelListEl = document.getElementById('model-list');
  const apiInfoEl = document.getElementById('api-info');
  const activeTitleEl = document.getElementById('active-session-title');
  const activeMetaEl = document.getElementById('active-session-meta');
  const termContainer = document.getElementById('terminal-container');

  const tabBtnTerminal = document.getElementById('tab-btn-terminal');
  const tabBtnKeys = document.getElementById('tab-btn-keys');
  const tabBtnDiagnostics = document.getElementById('tab-btn-diagnostics');
  const tabPaneTerminal = document.getElementById('tab-pane-terminal');
  const tabPaneKeys = document.getElementById('tab-pane-keys');
  const tabPaneDiagnostics = document.getElementById('tab-pane-diagnostics');

  const keysBaseUrlEl = document.getElementById('keys-base-url');
  const keysChatUrlEl = document.getElementById('keys-chat-url');
  const keysResponsesUrlEl = document.getElementById('keys-responses-url');
  const keysConfigPathEl = document.getElementById('keys-config-path');
  const clientSnippetOutput = document.getElementById('client-snippet-output');
  const btnCopyBaseUrl = document.getElementById('btn-copy-base-url');
  const btnToggleSnippetKey = document.getElementById('btn-toggle-snippet-key');
  const btnCopySnippet = document.getElementById('btn-copy-snippet');
  const btnOpenNewKey = document.getElementById('btn-open-new-key');
  const apiKeyListEl = document.getElementById('api-key-list');

  const btnNewSession = document.getElementById('btn-new-session');
  const btnNewModel = document.getElementById('btn-new-model');
  const btnSendEnter = document.getElementById('btn-send-enter');
  const btnSnapshot = document.getElementById('btn-snapshot');
  const btnDeleteSession = document.getElementById('btn-delete-session');

  const btnDiagHealth = document.getElementById('btn-diag-health');
  const btnDiagModels = document.getElementById('btn-diag-models');
  const btnDiagReset = document.getElementById('btn-diag-reset');
  const diagEndpointSelect = document.getElementById('diag-endpoint');
  const diagEffortSelect = document.getElementById('diag-effort');
  const diagContinueCheckbox = document.getElementById('diag-continue-checkbox');
  const diagChatMessages = document.getElementById('diag-chat-messages');

  const dialog = document.getElementById('new-session-dialog');
  const newSessionForm = document.getElementById('new-session-form');
  const btnCancelModal = document.getElementById('btn-cancel-modal');

  const modelDialog = document.getElementById('model-config-dialog');
  const modelConfigForm = document.getElementById('model-config-form');
  const modelModalTitle = document.getElementById('model-modal-title');
  const btnCancelModelModal = document.getElementById('btn-cancel-model-modal');
  const modelFlowPreview = document.getElementById('model-flow-preview');
  const modelIdInput = document.getElementById('model-id');
  const modelAliasesInput = document.getElementById('model-aliases');
  const modelAliasesPreview = document.getElementById('model-aliases-preview');
  const modelProviderSelect = document.getElementById('model-upstream-provider');
  const modelAgentSelect = document.getElementById('model-agent-kind');
  const modelLaunchInput = document.getElementById('model-launch-cmd');
  const modelSwitchInput = document.getElementById('model-switch-cmd');
  const modelUpstreamInput = document.getElementById('model-upstream');
  const modelCwdInput = document.getElementById('model-cwd');
  const modelMaxSessionsInput = document.getElementById('model-max-sessions');
  const modelIdleTtlInput = document.getElementById('model-idle-ttl');
  const modelStartupSettleInput = document.getElementById('model-startup-settle');
  const modelUseMarkersCheckbox = document.getElementById('model-use-markers');

  const apiKeySelect = document.getElementById('api-key-select');
  const apiKeyCustomInput = document.getElementById('api-key-custom-input');
  const btnCopyKey = document.getElementById('btn-copy-key');
  const btnAddKey = document.getElementById('btn-add-key');
  const apiKeyDialog = document.getElementById('api-key-dialog');
  const apiKeyForm = document.getElementById('api-key-form');
  const keyModalTitle = document.getElementById('key-modal-title');
  const btnCancelKeyModal = document.getElementById('btn-cancel-key-modal');
  const btnGenRandomKey = document.getElementById('btn-gen-random-key');
  const newKeyNameInput = document.getElementById('new-key-name');
  const newKeyValueInput = document.getElementById('new-key-value');
  const newKeyAllowAllCheckbox = document.getElementById('new-key-allow-all');
  const newKeyModelsScope = document.getElementById('new-key-models-scope');
  const newKeyModelChecks = document.getElementById('new-key-model-checks');
  const newKeyModelsInput = document.getElementById('new-key-models');

  const apiModelInput = document.getElementById('api-model-input');
  const configuredModelsDatalist = document.getElementById('configured-models-datalist');
  const apiPromptInput = document.getElementById('api-prompt-input');
  const apiStreamCheckbox = document.getElementById('api-stream-checkbox');
  const apiTestForm = document.getElementById('api-test-form');
  const btnSendApi = document.getElementById('btn-send-api');

  const savedCustomKey = localStorage.getItem('acp_api_key') || localStorage.getItem('gproxy_api_key');
  if (savedCustomKey) apiKeyCustomInput.value = savedCustomKey;
  apiKeyCustomInput.addEventListener('change', () => {
    localStorage.setItem('acp_api_key', apiKeyCustomInput.value.trim());
  });

  const PROVIDER_LABELS = {
    openai: 'OpenAI (GPT)',
    anthropic: 'Anthropic (Claude)',
    gemini: 'Google (Gemini)',
    codebuddy: 'CodeBuddy / 混元',
    custom: '自定义',
  };

  const AGENT_DEFAULTS = {
    codex: { provider: 'openai', launch: 'codex', settle: 1500 },
    claude: { provider: 'anthropic', launch: 'claude', settle: 1500 },
    codebuddy: { provider: 'codebuddy', launch: 'codebuddy -y', settle: 3500 },
    agy: { provider: 'gemini', launch: 'agy', settle: 1500 },
    auto: { provider: 'custom', launch: '', settle: 1200 },
    generic: { provider: 'custom', launch: 'bash', settle: 600 },
  };

  const MODEL_PRESETS = {
    'codex-gpt56': {
      id: 'gpt-5.6',
      aliases: ['gpt-5.6-pro'],
      upstream_provider: 'openai',
      agent_kind: 'codex',
      launch_command: 'codex',
      upstream_model: 'gpt-5.6-sol',
      switch_model_command: '/model gpt-5.6-sol',
      startup_settle_ms: 1500,
    },
    claude: {
      id: 'claude-sonnet-4-6',
      aliases: ['claude-sonnet'],
      upstream_provider: 'anthropic',
      agent_kind: 'claude',
      launch_command: 'claude',
      upstream_model: 'claude-sonnet-4-6',
      switch_model_command: '/model claude-sonnet-4-6',
      startup_settle_ms: 1500,
    },
    codebuddy: {
      id: 'codebuddy-hy4flash-free',
      aliases: ['hy4flash-free'],
      upstream_provider: 'codebuddy',
      agent_kind: 'codebuddy',
      launch_command: 'codebuddy -y --model hy4flash-free',
      upstream_model: 'hy4flash-free',
      switch_model_command: '/model hy4flash-free',
      startup_settle_ms: 3500,
    },
    agy: {
      id: 'agy-gemini-3.8-flash',
      aliases: ['gemini-3.8-flash'],
      upstream_provider: 'gemini',
      agent_kind: 'agy',
      launch_command: 'agy',
      upstream_model: 'gemini-3.8-flash-n',
      switch_model_command: '/model gemini-3.8-flash-n',
      startup_settle_ms: 1500,
    },
  };

  let sessions = [];
  let configuredModels = [];
  let configuredKeys = [];
  let activeSessionId = null;
  let ws = null;
  let term = null;
  let fitAddon = null;
  let reconnectTimer = null;
  let editingModelOriginalId = null;
  let editingKeyOriginalId = null;
  let revealKeyIds = new Set();
  let showSnippetKey = false;
  let launchTouched = false;
  let switchTouched = false;
  let providerTouched = false;
  let diagChatHistory = [];
  let diagLastResponseId = null;

  function switchMainTab(tab) {
    tabBtnTerminal.classList.toggle('active', tab === 'terminal');
    tabBtnKeys.classList.toggle('active', tab === 'keys');
    tabBtnDiagnostics.classList.toggle('active', tab === 'diagnostics');

    tabPaneTerminal.classList.toggle('hidden', tab !== 'terminal');
    tabPaneKeys.classList.toggle('hidden', tab !== 'keys');
    tabPaneDiagnostics.classList.toggle('hidden', tab !== 'diagnostics');

    if (tab === 'terminal' && fitAddon) {
      setTimeout(() => fitAddon.fit(), 30);
    }
  }

  tabBtnTerminal.addEventListener('click', () => switchMainTab('terminal'));
  tabBtnKeys.addEventListener('click', () => switchMainTab('keys'));
  tabBtnDiagnostics.addEventListener('click', () => switchMainTab('diagnostics'));

  function parseAliases(raw) {
    const seen = new Set();
    const out = [];
    for (const part of String(raw || '').split(/[,，\n]/)) {
      const t = part.trim();
      if (t && !seen.has(t)) {
        seen.add(t);
        out.push(t);
      }
    }
    return out;
  }

  function generateRandomKey() {
    const bytes = new Uint8Array(16);
    window.crypto.getRandomValues(bytes);
    return 'gp-' + Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
  }

  async function copyTextWithFeedback(text, btn, feedback = '已复制') {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      const orig = btn.textContent;
      btn.textContent = feedback;
      setTimeout(() => {
        btn.textContent = orig;
      }, 1400);
    } catch (_) {
      prompt('请手动复制：', text);
    }
  }

  function updateModelPreview() {
    const id = modelIdInput.value.trim() || '对外模型名';
    const aliases = parseAliases(modelAliasesInput.value).filter((a) => a !== id);
    const providerKey = modelProviderSelect.value || 'custom';
    const providerLabel = PROVIDER_LABELS[providerKey] || providerKey;
    const agent = modelAgentSelect.value || 'auto';
    const launch = modelLaunchInput.value.trim() || '启动命令';
    const upstream = modelUpstreamInput.value.trim();
    const switchCmd = modelSwitchInput.value.trim();

    modelAliasesPreview.innerHTML = '';
    for (const a of aliases) {
      const chip = document.createElement('span');
      chip.className = 'alias-tag';
      chip.textContent = a;
      modelAliasesPreview.appendChild(chip);
    }

    const reqNames = aliases.length ? `${id} / ${aliases.join(' / ')}` : id;
    const targetDesc = switchCmd || (upstream ? `上游 ${upstream}` : '沿用默认模型');
    modelFlowPreview.textContent = `客户端请求 [${reqNames}] ➔ ${providerLabel} · ${agent} (${launch}) ➔ ${targetDesc}`;
  }

  function ensureTerminal() {
    if (term) return;
    termContainer.innerHTML = '';
    term = new window.Terminal({
      cursorBlink: true,
      fontSize: 13,
      fontFamily: 'Menlo, Monaco, "Cascadia Mono", Consolas, monospace',
      theme: { background: '#000000' },
      scrollback: 5000,
    });
    fitAddon = new window.FitAddon.FitAddon();
    term.loadAddon(fitAddon);
    term.open(termContainer);
    fitAddon.fit();

    term.onData((data) => {
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: 'input', data }));
      }
    });

    term.onResize(({ cols, rows }) => {
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: 'resize', cols, rows }));
      }
    });

    window.addEventListener('resize', () => {
      if (fitAddon && !tabPaneTerminal.classList.contains('hidden')) {
        fitAddon.fit();
      }
    });
  }

  function connectSession(sessionId) {
    activeSessionId = sessionId;
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    if (ws) {
      ws.onclose = null;
      ws.close();
      ws = null;
    }

    ensureTerminal();
    term.reset();
    fitAddon.fit();

    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const url = `${proto}//${location.host}/ws/terminal/${encodeURIComponent(sessionId)}`;
    ws = new WebSocket(url);
    ws.binaryType = 'arraybuffer';

    ws.onopen = () => {
      if (fitAddon) {
        fitAddon.fit();
        ws.send(JSON.stringify({ type: 'resize', cols: term.cols, rows: term.rows }));
      }
    };

    ws.onmessage = (evt) => {
      if (typeof evt.data === 'string') {
        try {
          const msg = JSON.parse(evt.data);
          if (msg.type === 'connected') {
            updateToolbar();
          }
        } catch (_) {}
        return;
      }
      if (evt.data instanceof ArrayBuffer) {
        term.write(new Uint8Array(evt.data));
      }
    };

    ws.onclose = () => {
      if (activeSessionId === sessionId) {
        reconnectTimer = setTimeout(() => {
          if (activeSessionId === sessionId) connectSession(sessionId);
        }, 1500);
      }
    };

    renderSessions();
    updateToolbar();
  }

  function updateToolbar() {
    const s = sessions.find((item) => item.id === activeSessionId);
    if (!s) {
      activeTitleEl.textContent = '未选择终端会话';
      activeMetaEl.textContent = '';
      btnSendEnter.disabled = true;
      btnSnapshot.disabled = true;
      btnDeleteSession.disabled = true;
      return;
    }
    const idxLabel = typeof s.index === 'number' && s.index > 0 ? `#${s.index} ` : '';
    activeTitleEl.textContent = `${idxLabel}${s.name}`;
    activeMetaEl.textContent = `model=${s.model_alias} · agent=${s.detected_agent} · id=${s.id}`;
    if (!apiModelInput.value.trim()) {
      apiModelInput.placeholder = `默认: ${s.model_alias}`;
    }
    btnSendEnter.disabled = false;
    btnSnapshot.disabled = false;
    btnDeleteSession.disabled = false;
  }

  function renderSessions() {
    if (!sessions.length) {
      sessionListEl.innerHTML =
        '<div class="empty-hint">暂无运行中终端（收到已配置模型的请求后会自动拉起）</div>';
      return;
    }
    sessionListEl.innerHTML = '';
    for (const s of sessions) {
      const card = document.createElement('div');
      card.className = 'session-item' + (s.id === activeSessionId ? ' active' : '');
      const statusClass = !s.alive ? 'badge-dead' : s.busy ? 'badge-busy' : 'badge-idle';
      const statusText = !s.alive ? 'dead' : s.busy ? 'busy' : 'idle';
      const ownerLabel = s.owner_key_id ? ` · owner=${escapeHtml(s.owner_key_id)}` : '';
      const managedTag = s.managed ? ' [auto]' : '';
      const activeModel = s.detected_model ? ` · active=${escapeHtml(s.detected_model)}` : '';
      card.innerHTML = `
        <div class="session-row">
          <span class="session-name"></span>
          <span class="badge ${statusClass}">${statusText}</span>
        </div>
        <div class="session-sub">model: ${escapeHtml(s.model_alias)} · ${escapeHtml(s.detected_agent)}${activeModel} · turns=${s.turn_count || 0}${managedTag}${ownerLabel}</div>
      `;
      const idxPrefix = typeof s.index === 'number' && s.index > 0 ? `#${s.index} ` : '';
      card.querySelector('.session-name').textContent = `${idxPrefix}${s.name}`;
      card.addEventListener('click', () => {
        switchMainTab('terminal');
        connectSession(s.id);
      });
      sessionListEl.appendChild(card);
    }
  }

  function renderModels() {
    configuredModelsDatalist.innerHTML = '';
    for (const m of configuredModels) {
      const opt = document.createElement('option');
      opt.value = m.id;
      configuredModelsDatalist.appendChild(opt);
      for (const alias of m.aliases || []) {
        const aliasOpt = document.createElement('option');
        aliasOpt.value = alias;
        configuredModelsDatalist.appendChild(aliasOpt);
      }
    }

    if (!configuredModels.length) {
      modelListEl.innerHTML = '<div class="empty-hint">暂无配置模型，点击右上角添加</div>';
    } else {
      modelListEl.innerHTML = '';
      for (const m of configuredModels) {
        const card = document.createElement('div');
        card.className = 'model-item';
        const providerKey = m.upstream_provider || '';
        const providerLabel = PROVIDER_LABELS[providerKey] || providerKey;
        const providerBadge = providerLabel
          ? `<span class="badge badge-provider">${escapeHtml(providerLabel)}</span>`
          : '';
        const aliases = Array.isArray(m.aliases) ? m.aliases : [];
        const aliasText = aliases.length ? ` (+别名: ${aliases.map(escapeHtml).join(', ')})` : '';
        const upstreamArrow = m.upstream_model ? ` ➔ 上游: ${escapeHtml(m.upstream_model)}` : '';
        const switchPart = m.switch_model_command
          ? `<br/>切换指令: <code>${escapeHtml(m.switch_model_command)}</code>`
          : '';
        card.innerHTML = `
          <div class="model-row">
            <span class="model-id">${escapeHtml(m.id)}</span>
            <div class="model-badges">
              ${providerBadge}
              <span class="badge badge-agent">${escapeHtml(m.agent_kind || 'auto')}</span>
            </div>
          </div>
          <div class="model-sub">
            对外: ${escapeHtml(m.id)}${aliasText}${upstreamArrow}<br/>
            启动: <code>${escapeHtml(m.launch_command)}</code>${switchPart}
          </div>
          <div class="model-actions">
            <button type="button" class="btn btn-xs btn-use-model">测试</button>
            <button type="button" class="btn btn-xs btn-edit-model">编辑</button>
            <button type="button" class="btn btn-danger btn-xs btn-del-model">删除</button>
          </div>
        `;
        card.querySelector('.btn-use-model').addEventListener('click', () => {
          apiModelInput.value = m.id;
          switchMainTab('diagnostics');
          apiPromptInput.focus();
        });
        card.querySelector('.btn-edit-model').addEventListener('click', () => {
          openModelDialog(m);
        });
        card.querySelector('.btn-del-model').addEventListener('click', async () => {
          if (!confirm(`确认删除模型「${m.id}」？`)) return;
          const resp = await fetch(`/api/models/${encodeURIComponent(m.id)}`, { method: 'DELETE' });
          if (!resp.ok) {
            const data = await resp.json().catch(() => ({}));
            alert(data.error || '删除失败');
            return;
          }
          await Promise.all([refreshModels(), refreshInfo()]);
        });
        modelListEl.appendChild(card);
      }
    }
    renderClientSnippet();
  }

  function syncCustomKeyVisibility() {
    const isCustom = apiKeySelect.value === '__custom__';
    apiKeyCustomInput.classList.toggle('hidden', !isCustom);
  }

  function resolveSelectedApiKey() {
    if (apiKeySelect.value === '__custom__') {
      return apiKeyCustomInput.value.trim();
    }
    const found = configuredKeys.find((k) => k.id === apiKeySelect.value);
    return found ? found.key : '';
  }

  function renderClientSnippet() {
    const baseUrl = `${location.origin}/v1`;
    keysBaseUrlEl.textContent = baseUrl;
    keysChatUrlEl.textContent = `${location.origin}/v1/chat/completions`;
    keysResponsesUrlEl.textContent = `${location.origin}/v1/responses`;

    const selectedKeyObj =
      configuredKeys.find((k) => k.id === apiKeySelect.value) || configuredKeys[0];
    const displayKey = selectedKeyObj
      ? showSnippetKey
        ? selectedKeyObj.key
        : selectedKeyObj.key_masked
      : 'YOUR_API_KEY';
    const modelName = configuredModels[0]?.id || 'gpt-5.6';
    const termHintTarget = sessions[0]?.index ? String(sessions[0].index) : '1';
    const termHintName = sessions[0]?.name || 'my-terminal';
    clientSnippetOutput.textContent =
      `# 1) OpenAI 对话接口\n` +
      `curl ${location.origin}/v1/chat/completions \\\n` +
      `  -H "Authorization: Bearer ${displayKey}" \\\n` +
      `  -H "Content-Type: application/json" \\\n` +
      `  -d '{"model": "${modelName}", "messages": [{"role": "user", "content": "请只回复 OK"}]}'\n\n` +
      `# 2) 终端消息 API：列出终端 / 按序号(#index)或名字发消息与读取输出\n` +
      `curl ${location.origin}/api/terminals\n` +
      `curl -X POST ${location.origin}/api/terminals/${termHintTarget}/send \\\n` +
      `  -H "Content-Type: application/json" \\\n` +
      `  -d '{"message": "hello", "send_enter": true}'\n` +
      `curl -X POST ${location.origin}/api/terminals/send \\\n` +
      `  -H "Content-Type: application/json" \\\n` +
      `  -d '{"name": "${termHintName}", "message": "status?", "wait_reply": true}'\n` +
      `curl "${location.origin}/api/terminals/${termHintTarget}/messages?lines=100"`;
  }

  function renderKeyManager() {
    if (!configuredKeys.length) {
      apiKeyListEl.innerHTML = '<div class="empty-hint">暂无 API Key</div>';
      return;
    }
    apiKeyListEl.innerHTML = '';
    const canDelete = configuredKeys.length > 1;
    for (const k of configuredKeys) {
      const card = document.createElement('div');
      card.className = 'key-card';
      const revealed = revealKeyIds.has(k.id);
      const displaySecret = revealed ? k.key : k.key_masked;
      const models = Array.isArray(k.allowed_models) && k.allowed_models.length
        ? k.allowed_models
        : ['*'];
      const modelPills = models
        .map((m) =>
          m === '*'
            ? '<span class="alias-tag">全部模型 (*)</span>'
            : `<span class="alias-tag">${escapeHtml(m)}</span>`
        )
        .join('');

      card.innerHTML = `
        <div class="key-card-top">
          <div class="key-card-title">
            <span>${escapeHtml(k.name)}</span>
            <span class="badge badge-agent">${escapeHtml(k.id)}</span>
          </div>
          <div class="diag-actions">
            <button type="button" class="btn btn-xs btn-key-toggle">${revealed ? '隐藏' : '显示'}</button>
            <button type="button" class="btn btn-xs btn-key-copy">复制</button>
            <button type="button" class="btn btn-xs btn-key-edit">编辑权限</button>
            <button type="button" class="btn btn-xs btn-key-diag">去诊断</button>
            <button type="button" class="btn btn-danger btn-xs btn-key-del" ${canDelete ? '' : 'disabled title="至少保留一个 API Key"'}>删除</button>
          </div>
        </div>
        <div class="key-secret">${escapeHtml(displaySecret)}</div>
        <div class="alias-tags">${modelPills}</div>
      `;

      card.querySelector('.btn-key-toggle').addEventListener('click', () => {
        if (revealKeyIds.has(k.id)) revealKeyIds.delete(k.id);
        else revealKeyIds.add(k.id);
        renderKeyManager();
      });
      card.querySelector('.btn-key-copy').addEventListener('click', (e) => {
        copyTextWithFeedback(k.key, e.currentTarget);
      });
      card.querySelector('.btn-key-edit').addEventListener('click', () => {
        openApiKeyDialog(k);
      });
      card.querySelector('.btn-key-diag').addEventListener('click', () => {
        apiKeySelect.value = k.id;
        localStorage.setItem('acp_selected_key_id', k.id);
        syncCustomKeyVisibility();
        switchMainTab('diagnostics');
      });
      card.querySelector('.btn-key-del').addEventListener('click', async () => {
        if (!confirm(`确认删除 API Key「${k.name}」？使用该 Key 的外部客户端将立即失去访问权限。`)) {
          return;
        }
        const resp = await fetch(`/api/keys/${encodeURIComponent(k.id)}`, { method: 'DELETE' });
        const data = await resp.json().catch(() => ({}));
        if (!resp.ok) {
          alert(data.error || '删除 API Key 失败');
          return;
        }
        await Promise.all([refreshApiKeys(), refreshInfo()]);
      });
      apiKeyListEl.appendChild(card);
    }
  }

  function renderApiKeys() {
    const savedId = localStorage.getItem('acp_selected_key_id') || localStorage.getItem('gproxy_selected_key_id');
    const prevValue = apiKeySelect.value;
    apiKeySelect.innerHTML = '';

    for (const k of configuredKeys) {
      const opt = document.createElement('option');
      opt.value = k.id;
      const modelsDesc =
        !k.allowed_models || !k.allowed_models.length || k.allowed_models.includes('*')
          ? '全部模型'
          : k.allowed_models.join(', ');
      opt.textContent = `${k.name} (${k.key_masked}) · ${modelsDesc}`;
      apiKeySelect.appendChild(opt);
    }

    const customOpt = document.createElement('option');
    customOpt.value = '__custom__';
    customOpt.textContent = '手动输入其他 Key...';
    apiKeySelect.appendChild(customOpt);

    const preferDemo = configuredKeys.find((k) => k.name === 'demo');
    const candidates = [prevValue, savedId, preferDemo?.id, configuredKeys[0]?.id, '__custom__'];
    const picked = candidates.find(
      (id) =>
        id &&
        (id === '__custom__' || configuredKeys.some((k) => k.id === id))
    );
    if (picked) {
      apiKeySelect.value = picked;
    }
    syncCustomKeyVisibility();
    renderKeyManager();
    renderClientSnippet();
  }

  async function refreshApiKeys() {
    try {
      const resp = await fetch('/api/keys');
      const data = await resp.json();
      configuredKeys = data.keys || [];
      renderApiKeys();
    } catch (err) {
      console.error('refreshApiKeys failed', err);
    }
  }

  function openApiKeyDialog(existing = null) {
    editingKeyOriginalId = existing ? existing.id : null;
    keyModalTitle.textContent = existing ? `编辑 API Key: ${existing.name}` : '新增 API Key';

    newKeyNameInput.value = existing ? existing.name : '';
    newKeyValueInput.value = existing ? existing.key : '';

    const allowed = existing && Array.isArray(existing.allowed_models)
      ? existing.allowed_models
      : ['*'];
    const allowAll = allowed.length === 0 || allowed.includes('*');
    newKeyAllowAllCheckbox.checked = allowAll;
    newKeyModelsScope.classList.toggle('hidden', allowAll);

    const knownNames = [];
    for (const m of configuredModels) {
      if (!knownNames.includes(m.id)) knownNames.push(m.id);
      for (const a of m.aliases || []) {
        if (!knownNames.includes(a)) knownNames.push(a);
      }
    }
    newKeyModelChecks.innerHTML = '';
    for (const name of knownNames) {
      const lbl = document.createElement('label');
      lbl.className = 'checkbox-inline';
      const cb = document.createElement('input');
      cb.type = 'checkbox';
      cb.value = name;
      cb.checked = !allowAll && allowed.includes(name);
      const span = document.createElement('span');
      span.textContent = name;
      lbl.appendChild(cb);
      lbl.appendChild(span);
      newKeyModelChecks.appendChild(lbl);
    }

    const extraModels = allowAll
      ? []
      : allowed.filter((m) => m !== '*' && !knownNames.includes(m));
    newKeyModelsInput.value = extraModels.join(', ');
    apiKeyDialog.showModal();
  }

  newKeyAllowAllCheckbox.addEventListener('change', () => {
    newKeyModelsScope.classList.toggle('hidden', newKeyAllowAllCheckbox.checked);
  });

  btnGenRandomKey.addEventListener('click', () => {
    newKeyValueInput.value = generateRandomKey();
  });

  apiKeySelect.addEventListener('change', () => {
    localStorage.setItem('acp_selected_key_id', apiKeySelect.value);
    syncCustomKeyVisibility();
    renderClientSnippet();
  });

  btnCopyKey.addEventListener('click', (e) => {
    const key = resolveSelectedApiKey();
    if (!key) {
      alert('当前没有可复制的 API Key');
      return;
    }
    copyTextWithFeedback(key, e.currentTarget);
  });

  btnCopyBaseUrl.addEventListener('click', (e) => {
    copyTextWithFeedback(`${location.origin}/v1`, e.currentTarget);
  });

  btnToggleSnippetKey.addEventListener('click', () => {
    showSnippetKey = !showSnippetKey;
    btnToggleSnippetKey.textContent = showSnippetKey ? '隐藏明文 Key' : '显示明文 Key';
    renderClientSnippet();
  });

  btnCopySnippet.addEventListener('click', (e) => {
    const selectedKeyObj =
      configuredKeys.find((k) => k.id === apiKeySelect.value) || configuredKeys[0];
    const key = selectedKeyObj ? selectedKeyObj.key : 'YOUR_API_KEY';
    const modelName = configuredModels[0]?.id || 'gpt-5.6';
    const realCmd =
      `curl ${location.origin}/v1/chat/completions \\\n` +
      `  -H "Authorization: Bearer ${key}" \\\n` +
      `  -H "Content-Type: application/json" \\\n` +
      `  -d '{"model": "${modelName}", "messages": [{"role": "user", "content": "请只回复 OK"}]}'`;
    copyTextWithFeedback(realCmd, e.currentTarget);
  });

  btnAddKey.addEventListener('click', () => openApiKeyDialog(null));
  btnOpenNewKey.addEventListener('click', () => openApiKeyDialog(null));
  btnCancelKeyModal.addEventListener('click', () => apiKeyDialog.close());

  apiKeyForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    let allowedModels;
    if (newKeyAllowAllCheckbox.checked) {
      allowedModels = ['*'];
    } else {
      const checked = Array.from(
        newKeyModelChecks.querySelectorAll('input[type="checkbox"]:checked')
      ).map((cb) => cb.value);
      const extras = parseAliases(newKeyModelsInput.value);
      allowedModels = Array.from(new Set([...checked, ...extras]));
      if (!allowedModels.length) {
        alert('请至少选择一个允许访问的模型，或勾选“允许访问全部模型”');
        return;
      }
    }

    const payload = {
      id: editingKeyOriginalId || '',
      name: newKeyNameInput.value.trim(),
      key: newKeyValueInput.value.trim(),
      allowed_models: allowedModels,
    };
    const resp = await fetch('/api/keys', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      alert(data.error || '保存 API Key 失败');
      return;
    }
    apiKeyDialog.close();
    if (data.id) {
      localStorage.setItem('acp_selected_key_id', data.id);
    }
    await Promise.all([refreshApiKeys(), refreshInfo()]);
  });

  function scrollChatToBottom() {
    diagChatMessages.scrollTop = diagChatMessages.scrollHeight;
  }

  function clearChatMessages(noticeText = '') {
    const sub =
      noticeText ||
      '发送消息后，如果当前模型暂无空闲终端，服务端会自动拉起智能体并切换模型；回复下方可按需展开「查看原始源码与诊断详情」。';
    diagChatMessages.innerHTML = `
      <div class="chat-empty">
        <div class="chat-empty-title">开始与代理后的模型对话</div>
        <div class="chat-empty-sub">${escapeHtml(sub)}</div>
      </div>
    `;
  }

  function removeChatEmpty() {
    const emptyEl = diagChatMessages.querySelector('.chat-empty');
    if (emptyEl) emptyEl.remove();
  }

  function extractAssistantText(endpoint, json) {
    if (!json || typeof json !== 'object') return '';
    if (endpoint === '/v1/responses') {
      if (typeof json.output_text === 'string') return json.output_text;
      if (Array.isArray(json.output)) {
        const parts = [];
        for (const item of json.output) {
          if (typeof item?.text === 'string') {
            parts.push(item.text);
          } else if (Array.isArray(item?.content)) {
            for (const c of item.content) {
              if (typeof c?.text === 'string') parts.push(c.text);
            }
          }
        }
        return parts.join('');
      }
      return '';
    }
    const content = json.choices?.[0]?.message?.content;
    if (typeof content === 'string') return content;
    if (Array.isArray(content)) {
      return content
        .map((c) => (typeof c === 'string' ? c : typeof c?.text === 'string' ? c.text : ''))
        .join('');
    }
    return '';
  }

  function extractUsageSummary(json) {
    const u = json?.usage;
    if (!u || typeof u !== 'object') return '';
    const total = u.total_tokens;
    const prompt = u.prompt_tokens ?? u.input_tokens;
    const completion = u.completion_tokens ?? u.output_tokens;
    if (typeof total === 'number') {
      if (typeof prompt === 'number' && typeof completion === 'number') {
        return `${total} tokens (${prompt}→${completion})`;
      }
      return `${total} tokens`;
    }
    if (typeof prompt === 'number' && typeof completion === 'number') {
      return `${prompt + completion} tokens (${prompt}→${completion})`;
    }
    return '';
  }

  function buildTracePillsHtml(status, elapsedMs, headers, usageText = '') {
    const items = [];
    if (status !== null && status !== undefined) {
      const cls = status >= 200 && status < 300 ? 'ok' : 'err';
      items.push(`<span class="trace-pill ${cls}">HTTP ${status}</span>`);
    }
    if (elapsedMs !== null && elapsedMs !== undefined) {
      items.push(`<span class="trace-pill">耗时 ${elapsedMs} ms</span>`);
    }
    if (usageText) {
      items.push(`<span class="trace-pill">${escapeHtml(usageText)}</span>`);
    }
    const sid = headers?.get('x-any-cli-proxy-session-id') || headers?.get('x-gemini-proxy-session-id');
    const mode = headers?.get('x-any-cli-proxy-turn-mode') || headers?.get('x-gemini-proxy-turn-mode');
    const detected = headers?.get('x-any-cli-proxy-detected-model') || headers?.get('x-gemini-proxy-detected-model');
    const reqEffort = headers?.get('x-any-cli-proxy-requested-effort') || headers?.get('x-gemini-proxy-requested-effort');
    const detEffort = headers?.get('x-any-cli-proxy-detected-effort') || headers?.get('x-gemini-proxy-detected-effort');
    const switched = headers?.get('x-any-cli-proxy-model-switched') || headers?.get('x-gemini-proxy-model-switched');
    const rotated = headers?.get('x-any-cli-proxy-account-rotated') || headers?.get('x-gemini-proxy-account-rotated');

    if (mode) items.push(`<span class="trace-pill">对话模式: ${escapeHtml(mode)}</span>`);
    if (detected) items.push(`<span class="trace-pill">感知模型: ${escapeHtml(detected)}</span>`);
    if (reqEffort) items.push(`<span class="trace-pill">请求思考: ${escapeHtml(reqEffort)}</span>`);
    if (detEffort) items.push(`<span class="trace-pill">感知思考: ${escapeHtml(detEffort)}</span>`);
    if (switched) items.push(`<span class="trace-pill">触发切换: ${escapeHtml(switched)}</span>`);
    if (rotated) items.push(`<span class="trace-pill">自动换号: ${escapeHtml(rotated)}</span>`);
    if (sid) items.push(`<span class="trace-pill">命中终端: ${escapeHtml(sid)}</span>`);
    return items.join('');
  }

  function buildRawDetailsEl({
    status,
    elapsedMs,
    headers,
    usageText = '',
    requestBody = null,
    rawResponse = '',
    openByDefault = false,
  }) {
    const details = document.createElement('details');
    details.className = 'chat-raw-details';
    if (openByDefault) details.open = true;

    const summary = document.createElement('summary');
    summary.textContent = '查看原始源码与诊断详情';
    details.appendChild(summary);

    const section = document.createElement('div');
    section.className = 'chat-raw-section';

    const pillsHtml = buildTracePillsHtml(status, elapsedMs, headers, usageText);
    if (pillsHtml) {
      const traceBar = document.createElement('div');
      traceBar.className = 'diag-trace-bar';
      traceBar.innerHTML = pillsHtml;
      section.appendChild(traceBar);
    }

    if (rawResponse) {
      const block = document.createElement('div');
      block.className = 'chat-raw-block';
      const head = document.createElement('div');
      head.className = 'chat-raw-block-head';
      head.innerHTML = '<span>原始响应源码</span>';
      const copyBtn = document.createElement('button');
      copyBtn.type = 'button';
      copyBtn.className = 'btn btn-xs';
      copyBtn.textContent = '复制原始响应';
      copyBtn.addEventListener('click', () => copyTextWithFeedback(rawResponse, copyBtn));
      head.appendChild(copyBtn);
      const pre = document.createElement('pre');
      pre.className = 'chat-raw-pre';
      pre.textContent = rawResponse;
      block.appendChild(head);
      block.appendChild(pre);
      section.appendChild(block);
    }

    if (requestBody) {
      const reqText =
        typeof requestBody === 'string' ? requestBody : JSON.stringify(requestBody, null, 2);
      const block = document.createElement('div');
      block.className = 'chat-raw-block';
      const head = document.createElement('div');
      head.className = 'chat-raw-block-head';
      head.innerHTML = '<span>请求载荷 (Request Payload)</span>';
      const pre = document.createElement('pre');
      pre.className = 'chat-raw-pre';
      pre.textContent = reqText;
      block.appendChild(head);
      block.appendChild(pre);
      section.appendChild(block);
    }

    details.appendChild(section);
    return details;
  }

  function appendUserMessage(text) {
    removeChatEmpty();
    const msg = document.createElement('div');
    msg.className = 'chat-msg user';
    msg.innerHTML = `
      <div class="chat-bubble">
        <div class="chat-msg-header">
          <span class="chat-role-label">你</span>
        </div>
        <div class="chat-bubble-body"></div>
      </div>
    `;
    msg.querySelector('.chat-bubble-body').textContent = text;
    diagChatMessages.appendChild(msg);
    scrollChatToBottom();
  }

  function createAssistantMessage(modelLabel) {
    removeChatEmpty();
    const msg = document.createElement('div');
    msg.className = 'chat-msg assistant';
    msg.innerHTML = `
      <div class="chat-bubble">
        <div class="chat-msg-header">
          <div class="chat-msg-meta">
            <span class="chat-role-label">${escapeHtml(modelLabel || 'Assistant')}</span>
            <span class="chat-status-summary">正在等待终端响应...</span>
          </div>
          <div class="chat-msg-actions"></div>
        </div>
        <div class="chat-bubble-body">正在请求，若暂无空闲终端将自动拉起智能体...</div>
      </div>
    `;
    const bubble = msg.querySelector('.chat-bubble');
    const summaryEl = msg.querySelector('.chat-status-summary');
    const actionsEl = msg.querySelector('.chat-msg-actions');
    const bodyEl = msg.querySelector('.chat-bubble-body');

    diagChatMessages.appendChild(msg);
    scrollChatToBottom();

    return {
      setText(text) {
        bodyEl.textContent = text || '';
        scrollChatToBottom();
      },
      finalize({
        ok = true,
        status = null,
        elapsedMs = null,
        headers = null,
        text = '',
        rawResponse = '',
        requestBody = null,
        usageText = '',
      }) {
        if (!ok) msg.classList.add('error');
        bodyEl.textContent = text || (ok ? '(空响应)' : '请求失败');

        const metaParts = [];
        if (status !== null && status !== undefined) metaParts.push(`HTTP ${status}`);
        if (elapsedMs !== null && elapsedMs !== undefined) metaParts.push(`${elapsedMs}ms`);
        if (usageText) metaParts.push(usageText);
        const sid = headers?.get('x-any-cli-proxy-session-id') || headers?.get('x-gemini-proxy-session-id');
        if (sid) metaParts.push(`终端 ${sid}`);
        summaryEl.textContent = metaParts.join(' · ');

        actionsEl.innerHTML = '';
        if (sid) {
          const jumpBtn = document.createElement('button');
          jumpBtn.type = 'button';
          jumpBtn.className = 'btn btn-xs';
          jumpBtn.textContent = '查看该终端';
          jumpBtn.addEventListener('click', async () => {
            await refreshSessions();
            switchMainTab('terminal');
            connectSession(sid);
          });
          actionsEl.appendChild(jumpBtn);
        }

        const existingDetails = bubble.querySelector('.chat-raw-details');
        if (existingDetails) existingDetails.remove();
        bubble.appendChild(
          buildRawDetailsEl({
            status,
            elapsedMs,
            headers,
            usageText,
            requestBody,
            rawResponse,
            openByDefault: false,
          })
        );
        scrollChatToBottom();
      },
    };
  }

  function appendSystemMessage({
    title,
    summary,
    ok = true,
    status = null,
    elapsedMs = null,
    headers = null,
    rawText = '',
    openByDefault = false,
  }) {
    removeChatEmpty();
    const msg = document.createElement('div');
    msg.className = 'chat-msg system' + (ok ? '' : ' error');
    const metaParts = [];
    if (status !== null && status !== undefined) metaParts.push(`HTTP ${status}`);
    if (elapsedMs !== null && elapsedMs !== undefined) metaParts.push(`${elapsedMs}ms`);

    msg.innerHTML = `
      <div class="chat-bubble">
        <div class="chat-msg-header">
          <span class="chat-role-label">${escapeHtml(title || '系统检查')}</span>
          <span>${escapeHtml(metaParts.join(' · '))}</span>
        </div>
        <div class="chat-bubble-body"></div>
      </div>
    `;
    msg.querySelector('.chat-bubble-body').textContent = summary || '';
    if (rawText || headers) {
      msg.querySelector('.chat-bubble').appendChild(
        buildRawDetailsEl({
          status,
          elapsedMs,
          headers,
          rawResponse: rawText,
          openByDefault,
        })
      );
    }
    diagChatMessages.appendChild(msg);
    scrollChatToBottom();
  }

  function openModelDialog(existing = null) {
    editingModelOriginalId = existing ? existing.id : null;
    modelModalTitle.textContent = existing ? `编辑模型映射: ${existing.id}` : '配置模型映射与智能体';
    modelIdInput.readOnly = Boolean(existing);

    if (existing) {
      modelIdInput.value = existing.id || '';
      modelAliasesInput.value = (existing.aliases || []).join(', ');
      modelProviderSelect.value =
        existing.upstream_provider || AGENT_DEFAULTS[existing.agent_kind]?.provider || 'custom';
      modelAgentSelect.value = existing.agent_kind || 'codex';
      modelLaunchInput.value = existing.launch_command || '';
      modelSwitchInput.value = existing.switch_model_command || '';
      modelUpstreamInput.value = existing.upstream_model || '';
      modelCwdInput.value = existing.cwd || '';
      modelMaxSessionsInput.value = existing.max_sessions || 4;
      modelIdleTtlInput.value = existing.idle_ttl_secs || 1800;
      modelStartupSettleInput.value = existing.startup_settle_ms || 1200;
      modelUseMarkersCheckbox.checked = Boolean(existing.use_markers);
      launchTouched = true;
      switchTouched = true;
      providerTouched = true;
    } else {
      modelConfigForm.reset();
      modelAgentSelect.value = 'codex';
      modelProviderSelect.value = AGENT_DEFAULTS.codex.provider;
      modelLaunchInput.value = AGENT_DEFAULTS.codex.launch;
      modelAliasesInput.value = '';
      modelSwitchInput.value = '';
      modelUpstreamInput.value = '';
      modelCwdInput.value = '';
      modelMaxSessionsInput.value = 4;
      modelIdleTtlInput.value = 1800;
      modelStartupSettleInput.value = AGENT_DEFAULTS.codex.settle;
      modelUseMarkersCheckbox.checked = false;
      launchTouched = false;
      switchTouched = false;
      providerTouched = false;
    }
    updateModelPreview();
    modelDialog.showModal();
  }

  modelLaunchInput.addEventListener('input', () => {
    launchTouched = true;
    updateModelPreview();
  });
  modelSwitchInput.addEventListener('input', () => {
    switchTouched = true;
    updateModelPreview();
  });
  modelProviderSelect.addEventListener('change', () => {
    providerTouched = true;
    updateModelPreview();
  });
  modelIdInput.addEventListener('input', updateModelPreview);
  modelAliasesInput.addEventListener('input', updateModelPreview);

  modelAgentSelect.addEventListener('change', () => {
    const def = AGENT_DEFAULTS[modelAgentSelect.value] || AGENT_DEFAULTS.auto;
    if (!providerTouched) {
      modelProviderSelect.value = def.provider;
    }
    if (!launchTouched || !modelLaunchInput.value.trim()) {
      modelLaunchInput.value = def.launch;
    }
    if (!editingModelOriginalId) {
      modelStartupSettleInput.value = def.settle;
    }
    updateModelPreview();
  });

  modelUpstreamInput.addEventListener('input', () => {
    if (!switchTouched) {
      const up = modelUpstreamInput.value.trim();
      modelSwitchInput.value = up ? `/model ${up}` : '';
    }
    updateModelPreview();
  });

  for (const btn of modelDialog.querySelectorAll('.preset-chip')) {
    btn.addEventListener('click', () => {
      const preset = MODEL_PRESETS[btn.dataset.preset];
      if (!preset) return;
      if (!editingModelOriginalId) {
        modelIdInput.value = preset.id;
      }
      modelAliasesInput.value = (preset.aliases || []).join(', ');
      modelProviderSelect.value = preset.upstream_provider;
      modelAgentSelect.value = preset.agent_kind;
      modelLaunchInput.value = preset.launch_command;
      modelUpstreamInput.value = preset.upstream_model;
      modelSwitchInput.value = preset.switch_model_command;
      modelStartupSettleInput.value = preset.startup_settle_ms;
      launchTouched = true;
      switchTouched = true;
      providerTouched = true;
      updateModelPreview();
    });
  }

  for (const chip of document.querySelectorAll('.diag-chip')) {
    chip.addEventListener('click', () => {
      apiPromptInput.value = chip.dataset.prompt || '';
      apiPromptInput.focus();
    });
  }

  async function refreshModels() {
    try {
      const resp = await fetch('/api/models');
      const data = await resp.json();
      configuredModels = data.models || [];
      renderModels();
    } catch (err) {
      console.error('refreshModels failed', err);
    }
  }

  async function refreshSessions() {
    try {
      const resp = await fetch('/api/sessions');
      const data = await resp.json();
      sessions = data.sessions || [];
      if (activeSessionId && !sessions.some((s) => s.id === activeSessionId)) {
        activeSessionId = null;
      }
      if (!activeSessionId && sessions.length > 0) {
        connectSession(sessions[0].id);
      } else {
        renderSessions();
        updateToolbar();
      }
    } catch (err) {
      console.error('refreshSessions failed', err);
    }
  }

  async function refreshInfo() {
    try {
      const resp = await fetch('/api/info');
      const info = await resp.json();
      apiInfoEl.textContent =
        `POST ${location.origin}/v1/chat/completions | Keys: ${info.api_key_count} | Models: ${(info.models || []).length} | Timeout: ${info.request_timeout_secs}s`;
      if (info.config_path) {
        keysConfigPathEl.textContent = info.config_path;
      }
    } catch (_) {
      apiInfoEl.textContent = '无法读取服务信息';
    }
  }

  btnNewSession.addEventListener('click', () => dialog.showModal());
  btnCancelModal.addEventListener('click', () => dialog.close());

  btnNewModel.addEventListener('click', () => openModelDialog(null));
  btnCancelModelModal.addEventListener('click', () => modelDialog.close());

  btnDiagHealth.addEventListener('click', async () => {
    const t0 = performance.now();
    try {
      const resp = await fetch('/health');
      const text = await resp.text();
      appendSystemMessage({
        title: '服务健康检查 (/health)',
        summary: resp.ok ? `服务正常：${text.trim() || 'ok'}` : `检查失败 (HTTP ${resp.status})`,
        ok: resp.ok,
        status: resp.status,
        elapsedMs: Math.round(performance.now() - t0),
        headers: resp.headers,
        rawText: text,
      });
    } catch (err) {
      appendSystemMessage({
        title: '服务健康检查 (/health)',
        summary: `请求异常：${String(err)}`,
        ok: false,
      });
    }
  });

  btnDiagModels.addEventListener('click', async () => {
    const apiKey = resolveSelectedApiKey();
    if (!apiKey) {
      appendSystemMessage({
        title: '拉取 /v1/models',
        summary: '请先在上方选择或新增 API Key',
        ok: false,
      });
      return;
    }
    const t0 = performance.now();
    try {
      const resp = await fetch('/v1/models', {
        headers: { Authorization: `Bearer ${apiKey}` },
      });
      const text = await resp.text();
      let formatted = text;
      let summary = `HTTP ${resp.status}`;
      try {
        const json = JSON.parse(text);
        formatted = JSON.stringify(json, null, 2);
        if (resp.ok && Array.isArray(json.data)) {
          const names = json.data.map((m) => m.id).filter(Boolean);
          summary = `已拉取 ${names.length} 个可用模型：${names.join(', ') || '(无)'}`;
        } else if (!resp.ok) {
          summary = json?.error?.message || json?.error || `HTTP ${resp.status}`;
        }
      } catch (_) {}
      appendSystemMessage({
        title: '可用模型列表 (/v1/models)',
        summary,
        ok: resp.ok,
        status: resp.status,
        elapsedMs: Math.round(performance.now() - t0),
        headers: resp.headers,
        rawText: formatted,
      });
    } catch (err) {
      appendSystemMessage({
        title: '可用模型列表 (/v1/models)',
        summary: `请求异常：${String(err)}`,
        ok: false,
      });
    }
  });

  btnDiagReset.addEventListener('click', () => {
    diagChatHistory = [];
    diagLastResponseId = null;
    clearChatMessages('已开启新对话，上下文已重置。');
  });

  modelConfigForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    const id = modelIdInput.value.trim();
    const aliases = parseAliases(modelAliasesInput.value).filter((a) => a !== id);
    const upstreamProvider = modelProviderSelect.value.trim() || null;
    const launchCommand = modelLaunchInput.value.trim();
    const switchCmd = modelSwitchInput.value.trim();
    const upstream = modelUpstreamInput.value.trim();
    const cwd = modelCwdInput.value.trim();

    const payload = {
      id,
      aliases,
      upstream_provider: upstreamProvider,
      agent_kind: modelAgentSelect.value,
      upstream_model: upstream || null,
      switch_model_command: switchCmd || null,
      launch_command: launchCommand,
      use_markers: modelUseMarkersCheckbox.checked,
      max_sessions: Math.max(1, Number(modelMaxSessionsInput.value) || 4),
      idle_ttl_secs: Math.max(30, Number(modelIdleTtlInput.value) || 1800),
      startup_settle_ms: Math.max(0, Number(modelStartupSettleInput.value) || 1200),
    };
    if (cwd) {
      payload.cwd = cwd;
    }

    const resp = await fetch('/api/models', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      alert(data.error || '保存模型配置失败');
      return;
    }
    modelDialog.close();
    if (data.model && data.model.id) {
      apiModelInput.value = data.model.id;
    }
    await Promise.all([refreshModels(), refreshInfo()]);
  });

  newSessionForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    const payload = {
      name: document.getElementById('new-name').value.trim(),
      model_alias: document.getElementById('new-model').value.trim() || null,
      cwd: document.getElementById('new-cwd').value.trim() || null,
      startup_command: document.getElementById('new-cmd').value.trim() || null,
      agent_kind: document.getElementById('new-agent-kind').value,
      use_markers: document.getElementById('new-use-markers').checked,
    };
    const resp = await fetch('/api/sessions', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await resp.json();
    if (!resp.ok) {
      alert(data.error || '创建失败');
      return;
    }
    dialog.close();
    newSessionForm.reset();
    await refreshSessions();
    if (data.session && data.session.id) {
      switchMainTab('terminal');
      connectSession(data.session.id);
    }
  });

  btnSendEnter.addEventListener('click', async () => {
    if (!activeSessionId) return;
    await fetch(`/api/sessions/${encodeURIComponent(activeSessionId)}/input`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ text: '', send_enter: true }),
    });
  });

  btnSnapshot.addEventListener('click', async () => {
    if (!activeSessionId) return;
    const resp = await fetch(`/api/sessions/${encodeURIComponent(activeSessionId)}/snapshot`);
    const data = await resp.json();
    switchMainTab('diagnostics');
    appendSystemMessage({
      title: `终端文本快照 (${activeSessionId})`,
      summary: data.error ? `抓取失败：${data.error}` : '已抓取当前终端可见缓冲区快照（已展开源码）',
      ok: resp.ok && !data.error,
      status: resp.status,
      rawText: data.text || data.error || '',
      openByDefault: true,
    });
  });

  btnDeleteSession.addEventListener('click', async () => {
    if (!activeSessionId) return;
    if (!confirm('确认销毁该终端会话及其中运行的进程？')) return;
    await fetch(`/api/sessions/${encodeURIComponent(activeSessionId)}`, { method: 'DELETE' });
    if (ws) {
      ws.onclose = null;
      ws.close();
      ws = null;
    }
    activeSessionId = null;
    if (term) {
      term.dispose();
      term = null;
      fitAddon = null;
      termContainer.innerHTML =
        '<div class="terminal-placeholder">请选择左侧终端会话，或到「诊断测试」发一条请求自动拉起</div>';
    }
    await refreshSessions();
  });

  apiPromptInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      apiTestForm.requestSubmit();
    }
  });

  apiTestForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    const apiKey = resolveSelectedApiKey();
    const selected = sessions.find((s) => s.id === activeSessionId);
    const model =
      apiModelInput.value.trim() ||
      configuredModels[0]?.id ||
      (selected ? selected.model_alias : 'default');
    const prompt = apiPromptInput.value.trim();
    const stream = apiStreamCheckbox.checked;
    const endpoint = diagEndpointSelect.value;
    const continueConv = diagContinueCheckbox.checked;

    if (!apiKey) {
      appendSystemMessage({
        title: '未选择 API Key',
        summary: '请先在上方选择或新增 API Key 后再发送消息。',
        ok: false,
      });
      return;
    }
    if (!prompt) return;
    if (apiKeySelect.value === '__custom__') {
      localStorage.setItem('acp_api_key', apiKey);
    }

    let bodyObj;
    const effort = (diagEffortSelect?.value || '').trim();
    if (endpoint === '/v1/responses') {
      bodyObj = { model, stream, input: prompt };
      if (effort) {
        bodyObj.reasoning = { effort };
      }
      if (continueConv && diagLastResponseId) {
        bodyObj.previous_response_id = diagLastResponseId;
      }
    } else {
      const nextMsgs = continueConv
        ? [...diagChatHistory, { role: 'user', content: prompt }]
        : [{ role: 'user', content: prompt }];
      bodyObj = { model, stream, messages: nextMsgs };
      if (effort) {
        bodyObj.reasoning_effort = effort;
      }
    }

    apiPromptInput.value = '';
    appendUserMessage(prompt);
    const assistantMsg = createAssistantMessage(model);

    btnSendApi.disabled = true;
    const t0 = performance.now();

    try {
      const resp = await fetch(endpoint, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${apiKey}`,
        },
        body: JSON.stringify(bodyObj),
      });
      const elapsedMs = Math.round(performance.now() - t0);

      if (!resp.ok) {
        const rawErr = await resp.text();
        let errText = rawErr;
        try {
          const parsedErr = JSON.parse(rawErr);
          errText = parsedErr?.error?.message || parsedErr?.error || rawErr;
        } catch (_) {}
        assistantMsg.finalize({
          ok: false,
          status: resp.status,
          elapsedMs,
          headers: resp.headers,
          text: errText,
          rawResponse: rawErr,
          requestBody: bodyObj,
        });
        return;
      }

      if (!stream) {
        const rawText = await resp.text();
        let json = null;
        try {
          json = JSON.parse(rawText);
        } catch (_) {}

        if (json) {
          const replyText = extractAssistantText(endpoint, json);
          const usageText = extractUsageSummary(json);
          const prettyRaw = JSON.stringify(json, null, 2);

          if (endpoint === '/v1/responses') {
            if (json.id) diagLastResponseId = json.id;
          } else if (typeof replyText === 'string' && replyText) {
            diagChatHistory = [
              ...bodyObj.messages,
              { role: 'assistant', content: replyText },
            ];
          }

          assistantMsg.finalize({
            ok: true,
            status: resp.status,
            elapsedMs,
            headers: resp.headers,
            text: replyText,
            rawResponse: prettyRaw,
            requestBody: bodyObj,
            usageText,
          });
        } else {
          assistantMsg.finalize({
            ok: true,
            status: resp.status,
            elapsedMs,
            headers: resp.headers,
            text: rawText,
            rawResponse: rawText,
            requestBody: bodyObj,
          });
        }
      } else {
        const reader = resp.body.getReader();
        const decoder = new TextDecoder();
        let rawSse = '';
        let lineBuffer = '';
        let assembledText = '';
        let usageText = '';

        const processSseLine = (line) => {
          const trimmed = line.trim();
          if (!trimmed.startsWith('data:')) return;
          const payloadStr = trimmed.slice(5).trim();
          if (!payloadStr || payloadStr === '[DONE]') return;
          try {
            const ev = JSON.parse(payloadStr);
            if (endpoint === '/v1/responses') {
              if (ev?.response?.id) diagLastResponseId = ev.response.id;
              else if (ev?.id && !diagLastResponseId) diagLastResponseId = ev.id;

              if (typeof ev?.delta === 'string') {
                assembledText += ev.delta;
              } else if (
                ev?.type === 'response.completed' &&
                typeof ev?.response?.output_text === 'string' &&
                !assembledText
              ) {
                assembledText = ev.response.output_text;
              }
              const u = extractUsageSummary(ev.response || ev);
              if (u) usageText = u;
            } else {
              const delta = ev?.choices?.[0]?.delta?.content;
              if (typeof delta === 'string') {
                assembledText += delta;
              }
              const u = extractUsageSummary(ev);
              if (u) usageText = u;
            }
          } catch (_) {}
        };

        while (true) {
          const { value, done } = await reader.read();
          if (done) break;
          const chunk = decoder.decode(value, { stream: true });
          rawSse += chunk;
          lineBuffer += chunk;
          const lines = lineBuffer.split(/\r?\n/);
          lineBuffer = lines.pop() ?? '';
          for (const line of lines) {
            processSseLine(line);
          }
          if (assembledText) {
            assistantMsg.setText(assembledText);
          }
        }
        if (lineBuffer.trim()) {
          processSseLine(lineBuffer);
        }

        if (endpoint !== '/v1/responses' && assembledText) {
          diagChatHistory = [
            ...bodyObj.messages,
            { role: 'assistant', content: assembledText },
          ];
        }

        assistantMsg.finalize({
          ok: true,
          status: resp.status,
          elapsedMs: Math.round(performance.now() - t0),
          headers: resp.headers,
          text: assembledText,
          rawResponse: rawSse,
          requestBody: bodyObj,
          usageText,
        });
      }
    } catch (err) {
      assistantMsg.finalize({
        ok: false,
        elapsedMs: Math.round(performance.now() - t0),
        text: `请求异常：${String(err)}`,
        rawResponse: String(err),
        requestBody: bodyObj,
      });
    } finally {
      btnSendApi.disabled = false;
      refreshSessions();
    }
  });

  function escapeHtml(str) {
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
  }

  refreshInfo();
  refreshApiKeys();
  refreshModels();
  refreshSessions();
  setInterval(refreshSessions, 4000);
})();
