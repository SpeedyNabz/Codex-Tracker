// Starts the Vite preview server, runs the Playwright visual suite against it,
// and shuts down both child processes while preserving the test exit code.
// Made by Heavymask — https://heavymask.com

import { spawn, spawnSync } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const host = "127.0.0.1";
const port = 4173;
const baseUrl = `http://${host}:${port}/`;
const node = process.execPath;
const cwd = new URL("..", import.meta.url);
const viteCli = "node_modules/vite/bin/vite.js";

function start(command, args) {
  return spawn(command, args, {
    cwd,
    stdio: "inherit",
    windowsHide: true,
  });
}

async function waitForServer() {
  for (let attempt = 0; attempt < 80; attempt += 1) {
    try {
      const response = await fetch(baseUrl);
      if (response.ok) return;
    } catch {
      // Vite is still starting.
    }
    await delay(250);
  }
  throw new Error(`The Playwright preview server did not start at ${baseUrl}`);
}

function stop(child) {
  if (!child || child.exitCode !== null) return;
  child.kill();
}

const build = spawnSync(node, [viteCli, "build"], { cwd, stdio: "inherit", windowsHide: true });
if (build.error) throw build.error;
if (build.status !== 0) process.exit(build.status ?? 1);

const vite = start(node, [viteCli, "preview", "--host", host, "--port", String(port), "--strictPort"]);
let runner;
let exitCode = 1;

try {
  await waitForServer();
  runner = start(node, ["node_modules/@playwright/test/cli.js", "test", ...process.argv.slice(2)]);
  exitCode = await new Promise((resolve, reject) => {
    runner.once("error", reject);
    runner.once("exit", (code, signal) => resolve(code ?? (signal ? 1 : 0)));
  });
} finally {
  stop(runner);
  stop(vite);
}

process.exitCode = exitCode;
