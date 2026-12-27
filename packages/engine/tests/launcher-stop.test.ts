// A game ends with the command that started it. An author's `og` is the launcher, which runs
// the version's og, which runs the game: stopping any of them, or an MCP client leaving, must
// reach the game, or it keeps the GPU and the pipes it was given.
import { afterEach, beforeAll, expect, test } from "bun:test";
import { mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { ogBin } from "./support/og-bin.ts";

interface Started { exited: Promise<number>; kill(signal: string): void }
declare const Bun: {
  spawn(cmd: string[], options: { cwd: string; env: Record<string, string | undefined>; stdin: "pipe" | "ignore"; stdout: "pipe" | "ignore"; stderr: "ignore" }): Started;
  spawnSync(cmd: string[], options?: { env: Record<string, string | undefined> }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(pkg, "..", "..");
const launcherFile = join(repo, "packages", "launcher", "og.ts");
const evidence = join(repo, "target", "evidence", "launcher-stop");
const game = join(evidence, "game");
const cache = join(evidence, "cache");
const env = { ...process.env, ORIGIN_ENGINE_CACHE: cache, OG_ENGINE_VERSION: "", OG_RENDERER: "none" };

/** The live processes of this test: the game's bun host and every og over it. */
const running = () => {
  const { stdout } = Bun.spawnSync(["ps", "-axww", "-o", "pid=,stat=,command="]);
  return new TextDecoder().decode(stdout).split("\n").map((line) => line.trim().split(/\s+/))
    .filter(([, stat, ...command]) => stat && !stat.startsWith("Z") && command.some((arg) => arg.startsWith(evidence)))
    .map(([pid, , ...command]) => ({ pid: Number(pid), command: command.join(" ") }));
};
const until = async (what: () => boolean, seconds: number) => {
  for (const end = Date.now() + seconds * 1000; !what() && Date.now() < end; ) await new Promise((wake) => setTimeout(wake, 50));
  return what();
};
const hosted = () => running().some(({ command }) => command.includes("src/node/run.ts"));

beforeAll(async () => {
  rmSync(evidence, { recursive: true, force: true });
  const created = Bun.spawnSync(["bun", join(repo, "packages/create/bin/create.ts"), game, "--name", "Stopped"], { env });
  expect(created.exitCode, new TextDecoder().decode(created.stderr)).toBe(0);
  // This checkout's engine, installed as the version the game pins.
  const { engine: version } = JSON.parse(readFileSync(join(game, "og-project.json"), "utf8"));
  const { config } = (await import(launcherFile)) as { config(): { target: string } };
  const dist = join(cache, "engines", version, config().target);
  mkdirSync(join(dist, "bin"), { recursive: true });
  writeFileSync(join(dist, "origin-engine.json"), JSON.stringify({ build: { version } }));
  symlinkSync(ogBin(), join(dist, "bin", "og"));
  symlinkSync(pkg, join(dist, "engine"));
});
afterEach(() => {
  for (const { pid } of running()) Bun.spawnSync(["kill", "-KILL", String(pid)]);
});

/** Kills `started` once it hosts the game; everything under it is then gone within seconds. */
const endsWith = async (started: Started, signal: string) => {
  expect(await until(hosted, 60)).toBe(true);
  started.kill(signal);
  await started.exited;
  expect(await until(() => running().length === 0, 5), JSON.stringify(running())).toBe(true);
};

for (const signal of ["SIGTERM", "SIGINT", "SIGKILL"] as const) {
  test.skipIf(process.platform === "win32")(`${signal} to the launcher ends its headless game`, async () => {
    await endsWith(Bun.spawn(["bun", launcherFile, "run", game, "--headless", "--no-check", "--port", "0"], { cwd: game, env, stdin: "pipe", stdout: "pipe", stderr: "ignore" }), signal);
  }, 90_000);
}

test.skipIf(process.platform === "win32")("an MCP client that leaves ends the headless game its call runs", async () => {
  // The client owns the pipes, as an agent does; killing it closes them and signals nobody.
  const request = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "verify", arguments: { mode: "run", args: { headless: true, noCheck: true, port: 0 } } } });
  const client = `const og = require("node:child_process").spawn("bun", [${JSON.stringify(launcherFile)}, "mcp"], { stdio: ["pipe", "pipe", "ignore"] });
    og.stdin.write(${JSON.stringify(`${request}\n`)}); setInterval(() => {}, 1000);`;
  await endsWith(Bun.spawn(["bun", "-e", client], { cwd: game, env, stdin: "ignore", stdout: "ignore", stderr: "ignore" }), "SIGKILL");
}, 90_000);
