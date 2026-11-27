#!/usr/bin/env node

// npm is only a launcher. All CLI business logic runs in the Rust executable.
const { spawn } = require('node:child_process');
const { existsSync } = require('node:fs');
const { join, resolve } = require('node:path');
const root = resolve(__dirname, '..');
const name = process.platform === 'win32' ? 'nekostream.exe' : 'nekostream';
const candidates = process.env.NEKOSTREAM_RUST_BINARY
  ? [resolve(process.env.NEKOSTREAM_RUST_BINARY)]
  : [join(root, 'native', `${process.platform}-${process.arch}`, name),
     join(root, 'rust', 'app', 'target', 'release', name)];
const binary = candidates.find(existsSync);
if (!binary) {
  console.error('NekoStream Rust binary is missing for this platform. Build with npm run build:rust, or install the native release archive.');
  process.exitCode = 127;
} else {
  const child = spawn(binary, process.argv.slice(2), {
    stdio: 'inherit',
    env: { ...process.env, NEKOSTREAM_PLAYER_DIR: process.env.NEKOSTREAM_PLAYER_DIR || root },
  });
  const signals = new Map(['SIGINT', 'SIGTERM'].map((signal) =>
    [signal, () => { if (!child.killed) child.kill(signal); }]));
  for (const [signal, handler] of signals) process.on(signal, handler);
  child.on('error', (error) => {
    console.error(`Cannot launch NekoStream Rust: ${error.message}`);
    process.exitCode = 127;
  });
  child.on('exit', (code, signal) => {
    for (const [item, handler] of signals) process.removeListener(item, handler);
    process.exitCode = code ?? (signal === 'SIGINT' ? 130 : 1);
  });
}
