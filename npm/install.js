#!/usr/bin/env node
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { Readable } = require('node:stream');
const { pipeline } = require('node:stream/promises');

const pkg = require('./package.json');

if (process.env.ANY_CLI_PROXY_SKIP_DOWNLOAD === '1') {
  process.exit(0);
}

const ASSET_MAP = {
  'linux-x64': [
    { asset: 'any-cli-proxy-linux-x86_64', local: 'any-cli-proxy' },
    { asset: 'any-cli-proxy-gui-linux-x86_64', local: 'any-cli-proxy-gui' },
  ],
  'win32-x64': [
    { asset: 'any-cli-proxy-windows-x86_64.exe', local: 'any-cli-proxy.exe' },
    { asset: 'any-cli-proxy-gui-windows-x86_64.exe', local: 'any-cli-proxy-gui.exe' },
  ],
};

const key = `${process.platform}-${process.arch}`;
const targets = ASSET_MAP[key];
if (!targets) {
  console.warn(
    `[any-cli-proxy] No prebuilt binary mapped for ${key}. ` +
      `Build from source with Cargo or set ANY_CLI_PROXY_BIN.`
  );
  process.exit(0);
}

const baseUrl = (
  process.env.ANY_CLI_PROXY_DOWNLOAD_BASE_URL ||
  `https://github.com/beyondcy1013/any-cli-proxy/releases/download/v${pkg.version}`
).replace(/\/+$/, '');

const vendorDir = path.join(__dirname, 'vendor');

async function downloadFile(url, destPath) {
  const resp = await fetch(url, { redirect: 'follow' });
  if (!resp.ok || !resp.body) {
    throw new Error(`HTTP ${resp.status} ${resp.statusText}`);
  }
  await fs.promises.mkdir(path.dirname(destPath), { recursive: true });
  const tmpPath = `${destPath}.tmp-${process.pid}`;
  try {
    const writable = fs.createWriteStream(tmpPath);
    await pipeline(Readable.fromWeb(resp.body), writable);
    if (process.platform !== 'win32') {
      await fs.promises.chmod(tmpPath, 0o755);
    }
    await fs.promises.rename(tmpPath, destPath);
  } catch (err) {
    await fs.promises.rm(tmpPath, { force: true }).catch(() => {});
    throw err;
  }
}

(async () => {
  for (const item of targets) {
    const dest = path.join(vendorDir, item.local);
    if (fs.existsSync(dest)) continue;
    const url = `${baseUrl}/${item.asset}`;
    try {
      await downloadFile(url, dest);
      console.log(`[any-cli-proxy] Installed ${item.local}`);
    } catch (err) {
      console.warn(
        `[any-cli-proxy] Could not download ${url} (${err.message}). ` +
          `Set ANY_CLI_PROXY_BIN or build from source with "cargo build --release".`
      );
    }
  }
})();
