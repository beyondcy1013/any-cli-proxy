#!/usr/bin/env node
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');

const ext = process.platform === 'win32' ? '.exe' : '';
const binName = `any-cli-proxy-gui${ext}`;

const candidates = [
  process.env.ANY_CLI_PROXY_GUI_BIN,
  path.join(__dirname, '..', 'vendor', binName),
  path.join(__dirname, '..', '..', 'target', 'release', binName),
].filter(Boolean);

const binPath = candidates.find((p) => fs.existsSync(p));
if (!binPath) {
  console.error(
    `[any-cli-proxy-gui] Binary not found. Checked:\n` +
      candidates.map((c) => `  - ${c}`).join('\n') +
      `\nRun "node ${path.join(__dirname, '..', 'install.js')}" or build with "cargo build --release --features gui".`
  );
  process.exit(1);
}

const child = spawn(binPath, process.argv.slice(2), { stdio: 'inherit' });
for (const sig of ['SIGINT', 'SIGTERM']) {
  process.on(sig, () => {
    if (!child.killed) child.kill(sig);
  });
}
child.on('exit', (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }
  process.exit(code ?? 0);
});
