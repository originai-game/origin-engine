// The launcher's contract (packages/launcher/og.ts): what it accepts as
// signed, what an install leaves in the cache, which version a command runs.
import { afterAll, describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, utimesSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { ENGINE_PIN_RE, LAUNCHER_VERSION, VERSION_RE, config, install, installed } from "../og.ts";
import { installers } from "../build.ts";

const fixtures = join(import.meta.dir, "fixtures");
// Retries in this file wait milliseconds, not seconds.
process.env.ORIGIN_ENGINE_RETRY_MS = "1";
const made: string[] = [];
const scratch = (prefix: string) => {
  const d = mkdtempSync(join(tmpdir(), prefix));
  made.push(d);
  return d;
};
afterAll(() => {
  for (const d of made) rmSync(d, { recursive: true, force: true });
});
const read = (f: string) => readFileSync(join(fixtures, f));
const fixtureKey = read("test.pub").toString().split("\n")[1]!;

/** A signed channel whose fake engine and creator report their arguments, package and terminal status. */
function channel() {
  const dir = scratch("og-channel-");
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = randomBytes(8);
  const pubkey = Buffer.concat([Buffer.from("Ed"), id, publicKey.export({ format: "der", type: "spki" }).subarray(12)]).toString("base64");
  const target = config().target;
  const signFile = (file: string, comment: string) => {
    const sig = sign(null, createHash("blake2b512").update(readFileSync(file)).digest(), privateKey);
    const global = sign(null, Buffer.concat([sig, Buffer.from(comment)]), privateKey);
    writeFileSync(`${file}.minisig`, `untrusted comment: test\n${Buffer.concat([Buffer.from("ED"), id, sig]).toString("base64")}\ntrusted comment: ${comment}\n${global.toString("base64")}\n`);
  };
  const publish = (v: string, opts: { holds?: string; revision?: string; corrupt?: boolean; status?: number } = {}) => {
    const name = `origin-engine-${v}-${target}`;
    const stage = scratch("og-stage-");
    mkdirSync(join(stage, name, "bin"), { recursive: true });
    mkdirSync(join(stage, name, "engine"), { recursive: true });
    mkdirSync(join(stage, name, "create/bin"), { recursive: true });
    writeFileSync(join(stage, name, "origin-engine.json"), JSON.stringify({ build: { version: opts.holds ?? v, revision: opts.revision } }));
    const child = `#!/usr/bin/env bun
const args = process.argv.slice(2);
const status = ${opts.status ?? 0};
if (args.includes("--json")) console.log(JSON.stringify({ ok: status === 0, version: "${v}", engine: process.env.OG_ENGINE_PACKAGE, args }));
else console.log("engine ${v} " + process.env.OG_ENGINE_PACKAGE + " " + args.join(" "));
process.exit(status);
`;
    writeFileSync(join(stage, name, "bin/og"), child);
    writeFileSync(join(stage, name, "create/bin/create.ts"), child);
    chmodSync(join(stage, name, "bin/og"), 0o755);
    mkdirSync(join(dir, v), { recursive: true });
    const archive = join(dir, v, `${name}.tar.gz`);
    spawnSync("tar", ["-czf", archive, "-C", stage, name]);
    rmSync(stage, { recursive: true, force: true });
    const sum = createHash("sha256").update(readFileSync(archive)).digest("hex");
    if (v.includes("+")) {
      const revision = v.split("+")[1]!;
      const key = `${revision}/${target}.tar.gz`;
      mkdirSync(join(dir, revision), { recursive: true });
      mkdirSync(join(dir, "main"), { recursive: true });
      writeFileSync(join(dir, key), readFileSync(archive));
      const build = JSON.stringify({ version: v, revision, builtAt: new Date().toISOString(), targets: {
        [target]: { url: `https://origin-engine-builds.s3.bhs.io.cloud.ovh.net/${key}`, sha256: opts.corrupt ? "0".repeat(64) : sum },
      } });
      writeFileSync(join(dir, revision, "build.json"), build);
      writeFileSync(join(dir, "main/latest.json"), build);
      return;
    }
    writeFileSync(join(dir, v, "SHA256SUMS"), `${opts.corrupt ? "0".repeat(64) : sum}  ${name}.tar.gz\n`);
    signFile(join(dir, v, "SHA256SUMS"), `origin-engine ${v}`);
  };
  const latest = (v: string) => {
    mkdirSync(join(dir, "latest"), { recursive: true });
    writeFileSync(join(dir, "latest/manifest.json"), JSON.stringify({ version: v }));
  };
  const cache = scratch("og-cache-");
  return { dir, pubkey, publish, latest, cache, c: { cache, downloads: dir, builds: dir, pubkey, target } };
}

const unix = process.platform !== "win32";

/**
 * The channel served over HTTP,
 * with hooks that fail a request, cut an archive halfway, and record the
 * Range each archive request asked for.
 */
function served(ch: ReturnType<typeof channel>) {
  const ranges: (string | null)[] = [];
  const plan = { fail: 0, cut: 0, status: 503, missing: 404 };
  const server = Bun.serve({
    port: 0,
    fetch(req) {
      const path = decodeURIComponent(new URL(req.url).pathname).slice(1);
      const file = join(ch.dir, path);
      if (!existsSync(file) || !statSync(file).isFile()) return new Response("no", { status: plan.missing });
      const bytes = readFileSync(file);
      if (!path.endsWith(".tar.gz")) return new Response(bytes);
      ranges.push(req.headers.get("range"));
      if (plan.fail > 0) {
        plan.fail--;
        return new Response("busy", { status: plan.status });
      }
      const from = Number(/^bytes=(\d+)-$/.exec(req.headers.get("range") ?? "")?.[1] ?? 0);
      const body = bytes.subarray(from);
      const headers: Record<string, string> = { "content-length": String(body.length) };
      if (from > 0) headers["content-range"] = `bytes ${from}-${bytes.length - 1}/${bytes.length}`;
      if (plan.cut > 0) {
        plan.cut--;
        // Half the body, then the connection breaks.
        const half = body.subarray(0, Math.floor(body.length / 2));
        const stream = new ReadableStream({
          start(c) {
            c.enqueue(half);
            setTimeout(() => c.error(new Error("cut")), 20);
          },
        });
        return new Response(stream, { status: from > 0 ? 206 : 200, headers });
      }
      return new Response(body, { status: from > 0 ? 206 : 200, headers });
    },
  });
  return { url: `http://127.0.0.1:${server.port}`, ranges, plan, stop: () => server.stop(true) };
}

describe.if(unix)("install events", () => {
  test("the installed launcher carries its generated project-input metadata", () => {
    const home = scratch("og-installer-");
    const file = join(home, "install.sh");
    writeFileSync(file, installers().sh);
    const install = spawnSync("sh", [file], { env: { ...process.env, ORIGIN_HOME: home }, encoding: "utf8" });
    expect(install.status).toBe(0);
    const version = spawnSync(join(home, "bin/og"), ["--launcher-version", "--json"], { encoding: "utf8" });
    expect(version.stderr).toBe("");
    expect(version.status).toBe(0);
    expect(JSON.parse(version.stdout)).toEqual({ ok: true, launcherVersion: LAUNCHER_VERSION });
  });

  const og = join(import.meta.dir, "../og.ts");
  const run = async (ch: ReturnType<typeof channel>, downloads: string, args: string[], cwd: string, extra: Record<string, string> = {}) => {
    const p = Bun.spawn(["bun", og, ...args], {
      cwd,
      stdout: "pipe",
      stderr: "pipe",
      env: { ...process.env, ORIGIN_ENGINE_CACHE: ch.cache, ORIGIN_ENGINE_DOWNLOADS: downloads, ORIGIN_ENGINE_BUILDS: ch.dir, ORIGIN_ENGINE_PUBKEY: ch.pubkey, OG_ENGINE_VERSION: "", ORIGIN_ENGINE_RETRY_MS: "10", ...extra },
    });
    const [stdout, stderr, code] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), p.exited]);
    const records = args.includes("--json") ? stdout.replace(/\n$/, "").split("\n").map((line) => {
      const record = JSON.parse(line) as Record<string, any>;
      expect(record).not.toBeNull();
      expect(typeof record).toBe("object");
      expect(Array.isArray(record)).toBe(false);
      return record;
    }) : [];
    if (args.includes("--json")) {
      expect(typeof records.at(-1)?.ok).toBe("boolean");
      expect(records.filter((record) => typeof record.ok === "boolean")).toHaveLength(1);
    }
    const events = records.filter((record) => typeof record.event === "string");
    return { code, stdout, stderr, events, records, result: records.at(-1) };
  };
  const kinds = (events: Record<string, any>[]) => events.map((e) => e.event).filter((k, i, all) => k !== "download" || all[i - 1] !== "download");

  test("og engine install --json preserves typed progress before one terminal result, including cached installs", async () => {
    const ch = channel();
    ch.publish("3.1.0");
    const http = served(ch);
    try {
      const r = await run(ch, http.url, ["engine", "install", "3.1.0", "--json"], tmpdir());
      expect(r.code).toBe(0);
      expect(kinds(r.events)).toEqual(["resolve", "download", "verify", "unpack", "installed"]);
      const dist = join(ch.cache, "engines/3.1.0", ch.c.target);
      expect(r.events[0]).toEqual({ event: "resolve", version: "3.1.0", target: ch.c.target });
      const size = statSync(join(ch.dir, "3.1.0", `origin-engine-3.1.0-${ch.c.target}.tar.gz`)).size;
      expect(r.events.filter((e) => e.event === "download").at(-1)).toEqual({ event: "download", bytes: size, total: size });
      expect(r.events.at(-1)).toEqual({ event: "installed", version: "3.1.0", path: dist, cached: false });
      expect(r.result).toEqual({ ok: true, command: "engine install", version: "3.1.0", path: dist, cached: false });
      const again = await run(ch, http.url, ["engine", "install", "3.1.0", "--json"], tmpdir());
      expect(again.events).toEqual([{ event: "resolve", version: "3.1.0", target: ch.c.target }, { event: "installed", version: "3.1.0", path: dist, cached: true }]);
      expect(again.result).toEqual({ ok: true, command: "engine install", version: "3.1.0", path: dist, cached: true });
      // Nothing is left in tmp/ but the directory.
      expect(readdirSync(join(ch.cache, "tmp"))).toEqual([]);
    } finally {
      http.stop();
    }
  });

  test("development pins install and run, including when creating and then running a project", async () => {
    const ch = channel();
    const cwd = scratch("og-development-");
    const revision = "0123456789abcdef0123456789abcdef01234567";
    const pin = `4.0.0+${revision}`;
    expect(VERSION_RE.test(pin)).toBe(false);
    expect(ENGINE_PIN_RE.test(pin)).toBe(true);
    for (const bad of [pin.slice(0, -1), pin + "a", pin.toUpperCase(), pin.slice(0, -1) + "g"]) expect(ENGINE_PIN_RE.test(bad)).toBe(false);
    ch.publish(pin, { revision });
    ch.latest(pin);
    const dist = await install(ch.c, pin);
    expect((await run(ch, ch.dir, ["engine", "install", "latest", "--json"], cwd)).result).toMatchObject({ code: "not_found" });
    expect((await run(ch, ch.dir, ["--version", "--json"], cwd)).result).toMatchObject({ version: pin });
    ch.publish("3.9.0");
    ch.latest("3.9.0");
    expect((await run(ch, ch.dir, ["engine", "install", "latest", "--json"], cwd)).result).toMatchObject({ version: "3.9.0" });
    expect((await run(ch, ch.dir, ["test", "--json"], cwd)).result).toMatchObject({ version: pin });
    expect((await run(ch, ch.dir, ["engine", "prune", "--dry-run", "--json"], cwd)).result).toMatchObject({ kept: [pin], wouldRemove: ["3.9.0"] });

    const created = await run(ch, ch.dir, ["create", "game", "--engine", pin, "--no-prompt", "--json"], cwd);
    expect(created.result).toMatchObject({ ok: true, version: pin, args: ["game", "--no-prompt", "--json"] });
    const project = join(cwd, "game");
    mkdirSync(project);
    writeFileSync(join(project, "og-project.json"), JSON.stringify({ engine: pin }));
    expect((await run(ch, ch.dir, ["engine", "path", "--json"], project)).result).toMatchObject({ version: pin, path: dist });
    expect((await run(ch, ch.dir, ["test", "--json"], project)).result).toMatchObject({ version: pin });
  });

  test("a development build.json, archive and cached dist must all match the full pin and revision", async () => {
    const ch = channel();
    const revision = "a".repeat(40);
    const pin = `4.0.0+${revision}`;
    const args = ["engine", "install", pin, "--json"];
    ch.publish(pin, { revision, corrupt: true });
    expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "checksum" });
    const pointer = join(ch.dir, revision, "build.json");
    const doc = JSON.parse(readFileSync(pointer, "utf8"));
    writeFileSync(pointer, JSON.stringify({ ...doc, revision: "b".repeat(40) }));
    expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "not_found" });
    doc.targets[ch.c.target].url = "https://example.org/unrelated.tar.gz";
    writeFileSync(pointer, JSON.stringify(doc));
    expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "checksum" });
    for (const opts of [{}, { revision: "b".repeat(40) }, { holds: "4.0.0", revision }]) {
      ch.publish(pin, opts);
      expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "unpack" });
      expect(installed(ch.c)).toEqual([]);
    }
    ch.publish(pin, { revision });
    const dist = await install(ch.c, pin);
    expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ cached: true, version: pin });
    for (const build of [{ version: pin, revision: "b".repeat(40) }, { version: "4.0.0", revision }]) {
      writeFileSync(join(dist, "origin-engine.json"), JSON.stringify({ build }));
      expect(installed(ch.c)).toEqual([]);
      expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "unpack" });
    }
  });

  test("the newest build is what every command takes by itself; latest is the newest release, only when named", async () => {
    const ch = channel();
    const cwd = scratch("og-channels-");
    const build = `4.0.1+${"d".repeat(40)}`;
    ch.publish("4.0.0");
    ch.latest("4.0.0");
    ch.publish(build, { revision: "d".repeat(40) });
    const result = async (args: string[], extra?: Record<string, string>, at = cwd) => (await run(ch, ch.dir, [...args, "--json"], at, extra)).result;
    expect(await result(["test"])).toMatchObject({ version: build });
    expect(await result(["engine", "install", "dev"])).toMatchObject({ ok: true, version: build, cached: true });
    expect(await result(["engine", "install", "latest"])).toMatchObject({ ok: true, version: "4.0.0", cached: false });
    expect(await result(["engine", "path", "dev"])).toMatchObject({ ok: true, version: build });
    expect(await result(["test"])).toMatchObject({ version: build });
    expect(await result(["create", "game"])).toMatchObject({ version: build, args: ["game", "--json"] });
    expect(await result(["create", "game", "--engine", "latest"])).toMatchObject({ version: "4.0.0" });
    const game = scratch("og-channels-game-");
    writeFileSync(join(game, "og-project.json"), JSON.stringify({ engine: "4.0.0" }));
    expect(await result(["upgrade"], {}, game)).toMatchObject({ version: build, args: ["upgrade", "--json", "--to", build] });
    expect(await result(["test"], { OG_ENGINE_VERSION: "dev" }, game)).toMatchObject({ version: build });
    expect(await result(["test"], {}, game)).toMatchObject({ version: "4.0.0" });
  });

  test("of two installed builds of one x.y.z the one built later is the newest, whatever its commit or install order", async () => {
    const ch = channel();
    const [older, newer] = ["f", "0"].map((d) => `4.0.1+${d.repeat(40)}`) as [string, string];
    for (const v of [newer, older]) {
      ch.publish(v, { revision: v.split("+")[1]! });
      const built = new Date(v === newer ? "2026-12-26" : "2026-12-19");
      utimesSync(await install(ch.c, v), built, built);
    }
    expect(installed(ch.c)).toEqual([newer, older]);
    expect((await run(ch, ch.dir, ["test", "--json"], ch.dir)).result).toMatchObject({ version: newer });
    expect((await run(ch, ch.dir, ["engine", "prune", "--dry-run", "--json"], ch.dir)).result).toMatchObject({ kept: [newer], wouldRemove: [older] });
  });

  test("dev says when the newest development build is not for this computer, or there is none", async () => {
    const ch = channel();
    const args = ["engine", "install", "dev", "--json"];
    expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "not_found" });
    ch.publish(`4.0.1+${"d".repeat(40)}`, { revision: "d".repeat(40) });
    const pointer = join(ch.dir, "main/latest.json");
    const doc = JSON.parse(readFileSync(pointer, "utf8"));
    writeFileSync(pointer, JSON.stringify({ ...doc, targets: { other: {} } }));
    const refused = (await run(ch, ch.dir, args, ch.dir)).result;
    expect(refused).toMatchObject({ ok: false, code: "not_found", retryable: false });
    expect(refused!.error).toContain(`has no ${ch.c.target} archive`);
    writeFileSync(pointer, JSON.stringify({ ...doc, version: "4.0.1" }));
    expect((await run(ch, ch.dir, args, ch.dir)).result).toMatchObject({ ok: false, code: "not_found" });
    expect(installed(ch.c)).toEqual([]);
  });

  test("a development pin installs after main has moved to a later build", async () => {
    const ch = channel();
    const older = `4.0.0+${"c".repeat(40)}`;
    ch.publish(older, { revision: "c".repeat(40) });
    ch.publish(`4.0.1+${"d".repeat(40)}`, { revision: "d".repeat(40) });
    expect((await run(ch, ch.dir, ["engine", "install", older, "--json"], ch.dir)).result).toMatchObject({ ok: true, version: older, cached: false });
  });

  test("a failed request is retried with a retry event, and a cut download resumes with a Range request", async () => {
    const ch = channel();
    ch.publish("3.2.0");
    const http = served(ch);
    try {
      http.plan.fail = 1;
      http.plan.cut = 1;
      const r = await run(ch, http.url, ["engine", "install", "3.2.0", "--json"], tmpdir());
      expect(r.code).toBe(0);
      const retries = r.events.filter((e) => e.event === "retry");
      expect(retries.map((e) => [e.attempt, e.max])).toEqual([[2, 5], [3, 5]]);
      expect(retries[0]!.reason).toContain("503");
      expect(retries[0]!.delayMs).toBe(10);
      expect(retries[1]!.delayMs).toBe(20);
      // 503, then the cut one from the start, then the rest from where it was cut.
      expect(http.ranges[0]).toBeNull();
      expect(http.ranges[1]).toBeNull();
      expect(http.ranges[2]).toMatch(/^bytes=[1-9]\d*-$/);
      expect(r.events.at(-1)!.event).toBe("installed");
      expect(JSON.parse(readFileSync(join(ch.cache, "engines/3.2.0", ch.c.target, "origin-engine.json"), "utf8")).build.version).toBe("3.2.0");
    } finally {
      http.stop();
    }
  });

  test("errors carry a stable code and whether to retry, exit 1, and leave no engine behind", async () => {
    const ch = channel();
    ch.publish("3.3.0", { corrupt: true });
    ch.publish("3.3.1");
    const http = served(ch);
    try {
      const error = async (args: string[], extra: Record<string, string> = {}) => {
        const r = await run(ch, http.url, args, tmpdir(), extra);
        expect(r.code).toBe(1);
        expect(r.stderr).toContain("og: ");
        expect(r.result).toEqual({ ok: false, error: r.events.at(-1)!.message, code: r.events.at(-1)!.code, retryable: r.events.at(-1)!.retryable });
        return r.events.at(-1)!;
      };
      expect(await error(["engine", "install", "9.9.9", "--json"])).toMatchObject({ event: "error", code: "not_found", retryable: false });
      expect(await error(["engine", "install", "3.3.0", "--json"], { ORIGIN_ENGINE_RETRIES: "2" })).toMatchObject({ event: "error", code: "checksum", retryable: true });
      expect(await error(["engine", "install", "3.3.1", "--json"], { ORIGIN_ENGINE_PUBKEY: fixtureKey })).toMatchObject({ event: "error", code: "signature", retryable: false });
      http.plan.fail = 3;
      http.plan.status = 502;
      expect(await error(["engine", "install", "3.3.1", "--json"], { ORIGIN_ENGINE_RETRIES: "3" })).toMatchObject({ event: "error", code: "network", retryable: true });
      expect(await error(["engine", "install", "not-a-version", "--json"])).toMatchObject({ event: "error", code: "usage", retryable: false });
      // The builds bucket answers 403 for a key that does not exist: an unpublished development build is not_found,
      // while a release channel's 403 stays a network error.
      http.plan.missing = 403;
      const builds = { ORIGIN_ENGINE_BUILDS: http.url };
      expect(await error(["engine", "install", `3.3.1+${"e".repeat(40)}`, "--json"], builds)).toMatchObject({ event: "error", code: "not_found", retryable: false });
      expect(await error(["engine", "install", "9.9.9", "--json"])).toMatchObject({ event: "error", code: "network", retryable: false });
      http.plan.missing = 404;
      expect(installed(ch.c)).toEqual([]);
    } finally {
      http.stop();
    }
  });

  test("in a project, install takes its pin; another command's install goes to stderr, or to stdout with --json", async () => {
    const ch = channel();
    ch.publish("3.4.0");
    ch.publish("3.4.1");
    const game = scratch("og-game-");
    writeFileSync(join(game, "og-project.json"), JSON.stringify({engine: "3.4.0"}));
    const pinned = await run(ch, ch.dir, ["engine", "install", "--json"], game);
    expect(pinned.events.at(-1)).toMatchObject({ event: "installed", version: "3.4.0", cached: false });
    writeFileSync(join(game, "og-project.json"), JSON.stringify({engine: "3.4.1"}));
    const quiet = await run(ch, ch.dir, ["test", "."], game);
    expect(quiet.stdout.trim()).toStartWith("engine 3.4.1 ");
    expect(quiet.stderr.split("\n").filter((l) => l.startsWith("{")).map((l) => JSON.parse(l).event)).toEqual(["resolve", "download", "verify", "unpack", "installed"]);
    rmSync(join(ch.cache, "engines/3.4.1"), { recursive: true });
    const json = await run(ch, ch.dir, ["test", ".", "--json"], game);
    // The child alone owns the terminal; the launcher only prepends progress.
    expect(json.events.map((e) => e.event)).toEqual(["resolve", "download", "verify", "unpack", "installed"]);
    expect(json.result).toEqual({ ok: true, version: "3.4.1", engine: join(ch.cache, "engines/3.4.1", ch.c.target, "engine"), args: ["test", ".", "--json"] });
    expect(json.stderr).not.toContain("{");
  });

  test("launcher-owned JSON results cover empty and pinned lists, paths, dry/real pruning and version", async () => {
    const ch = channel();
    const cwd = scratch("og-launcher-results-");
    const empty = await run(ch, ch.dir, ["engine", "list", "--json"], cwd);
    expect(empty.result).toEqual({ ok: true, command: "engine list", target: ch.c.target, pin: null, versions: [] });
    const emptyPrune = await run(ch, ch.dir, ["engine", "prune", "--json"], cwd);
    expect(emptyPrune.result).toEqual({ ok: true, command: "engine prune", dryRun: false, kept: [], removed: [] });
    const version = await run(ch, ch.dir, ["--launcher-version", "--json"], cwd);
    expect(version.result).toEqual({ ok: true, launcherVersion: LAUNCHER_VERSION });
    for (const v of ["3.6.0", "3.6.1", "3.6.2", "3.6.3"]) {
      ch.publish(v);
      await install(ch.c, v);
    }
    const game = join(cwd, "game");
    mkdirSync(game);
    writeFileSync(join(game, "og-project.json"), JSON.stringify({ engine: "3.6.0" }));
    const list = await run(ch, ch.dir, ["engine", "list", "--project", "game", "--json"], cwd);
    expect(list.result).toEqual({
      ok: true, command: "engine list", target: ch.c.target, pin: "3.6.0",
      versions: ["3.6.3", "3.6.2", "3.6.1", "3.6.0"].map((v) => ({ version: v, path: join(ch.cache, "engines", v, ch.c.target), pinned: v === "3.6.0" })),
    });
    const pinnedPath = await run(ch, ch.dir, ["engine", "path", "--json", "--project", game], cwd);
    expect(pinnedPath.result).toEqual({ ok: true, command: "engine path", version: "3.6.0", path: join(ch.cache, "engines/3.6.0", ch.c.target) });
    const explicitPath = await run(ch, ch.dir, ["engine", "path", "--json", "3.6.1"], cwd);
    expect(explicitPath.result).toEqual({ ok: true, command: "engine path", version: "3.6.1", path: join(ch.cache, "engines/3.6.1", ch.c.target) });
    const kept = ["3.6.3", "3.6.1", "3.6.0"];
    const dry = await run(ch, ch.dir, ["engine", "prune", "--project", game, "--keep", "3.6.1", "--dry-run", "--json"], cwd);
    expect(dry.result).toEqual({ ok: true, command: "engine prune", dryRun: true, kept, wouldRemove: ["3.6.2"] });
    expect(installed(ch.c)).toEqual(["3.6.3", "3.6.2", "3.6.1", "3.6.0"]);
    const prune = await run(ch, ch.dir, ["engine", "prune", "--project", game, "--keep", "3.6.1", "--json"], cwd);
    expect(prune.result).toEqual({ ok: true, command: "engine prune", dryRun: false, kept, removed: ["3.6.2"] });
    expect(installed(ch.c)).toEqual(kept);
    for (const args of [
      ["engine", "path", "9.9.9"], ["engine", "path", "not-a-version"],
      ["engine", "prune", "--keep"], ["engine", "prune", "--keep", "latest"],
      ["engine", "list", "--unknown"], ["engine", "install"],
    ]) {
      const failure = await run(ch, ch.dir, [...args, "--json"], cwd);
      expect(failure.code).toBe(1);
      expect(failure.result).toMatchObject({ ok: false, code: "usage", retryable: false });
      expect(failure.events.at(-1)).toMatchObject({ event: "error", code: "usage" });
    }
  });

  test("forwarded engine, upgrade and create children own their success/failure terminals and exit statuses", async () => {
    const ch = channel();
    const cwd = scratch("og-launcher-child-");
    for (const status of [0, 7]) {
      const v = `3.7.${status}`;
      ch.publish(v, { status });
      for (const [args, forwarded] of [
        [["test", "--json"], ["test", "--json"]],
        [["create", "game", "--engine", v, "--json"], ["game", "--json"]],
        [["upgrade", "--to", v, "--json"], ["upgrade", "--json", "--to", v]],
      ]) {
        const child = await run(ch, ch.dir, args!, cwd, { OG_ENGINE_VERSION: v });
        expect(child.code).toBe(status);
        expect(child.result).toEqual({ ok: status === 0, version: v, engine: join(ch.cache, "engines", v, ch.c.target, "engine"), args: forwarded });
        expect(child.events.at(-1)).toMatchObject({ event: "installed", version: v });
      }
    }
  });

  test("only explicit projects and declared project inputs override cwd, never asset, reference, output or projection paths", async () => {
    const ch = channel();
    ch.publish("3.8.0");
    ch.publish("3.8.1");
    const cwd = scratch("og-launcher-roots-");
    const game = join(cwd, "other game");
    mkdirSync(game);
    writeFileSync(join(cwd, "og-project.json"), JSON.stringify({ engine: "3.8.0" }));
    writeFileSync(join(game, "og-project.json"), JSON.stringify({ engine: "3.8.1" }));
    writeFileSync(join(cwd, "model.glb"), "mesh");
    const foreignAsset = join(game, "texture.png");
    writeFileSync(foreignAsset, "image");
    const trace = join(cwd, "trace.bin");
    writeFileSync(trace, "trace");
    const localLink = join(cwd, "node_modules/@origingame/engine");
    const foreignLink = join(game, "node_modules/@origingame/engine");
    const localArgs = [
      ["apply", "--input", JSON.stringify({ ops: [{ op: "importAsset", source: foreignAsset }] })],
      ["brief", "texture", "wall", "--reference", foreignAsset],
      ["build", "--out", game],
      ["run", "--out", foreignAsset],
      ["inspect", "model", foreignAsset],
      ["replay", "compare", foreignAsset],
      ["bake", "textures", foreignAsset],
      ["run", game, "--project", cwd],
    ];
    const projectArgs = [
      ...["run", "dev", "test", "check", "build", "explore", "render", "cost", "cook"].map((cmd) => [cmd, game]),
      ["run", "--headless", "--out", trace, game],
      ["dev", "--reset-db", "--allow-data-loss", game],
      ["render", "--audio", game],
      ["serve", "--allow-data-loss", "--dev", "--port", "8080", game],
      ["build", "--publish", "--out", cwd, game],
      ["replay", "record", game, "--out", trace],
      ["replay", "compare", trace, game],
      ["bake", "lightmaps", game],
      ["bake", "probes", game],
      ["run", "--", game],
    ];
    for (const [cases, root, version, otherLink] of [
      [localArgs, cwd, "3.8.0", foreignLink],
      [projectArgs, game, "3.8.1", localLink],
    ] as const) {
      for (const args of cases) {
        rmSync(localLink, { force: true });
        rmSync(foreignLink, { force: true });
        const end = args.indexOf("--");
        const forwarded = end < 0 ? [...args, "--json"] : [...args.slice(0, end), "--json", ...args.slice(end)];
        const child = await run(ch, ch.dir, forwarded, cwd);
        const engine = join(ch.cache, "engines", version, ch.c.target, "engine");
        expect(child.code).toBe(0);
        expect(child.result).toEqual({ ok: true, version, engine, args: forwarded });
        expect(realpathSync(join(root, "node_modules/@origingame/engine"))).toBe(realpathSync(engine));
        expect(existsSync(otherLink)).toBe(false);
      }
    }
    rmSync(localLink, { force: true });
    rmSync(foreignLink, { force: true });
    const selected = await run(ch, ch.dir, ["inspect", "model", "model.glb", "--project", "other game", "--json"], cwd);
    expect(selected.result).toMatchObject({ ok: true, version: "3.8.1" });
    expect(existsSync(join(game, "node_modules/@origingame/engine"))).toBe(true);
    expect(existsSync(join(cwd, "node_modules/@origingame/engine"))).toBe(false);
    const pinnedInstall = await run(ch, ch.dir, ["engine", "install", "--project", game, "--json"], cwd);
    expect(pinnedInstall.result).toMatchObject({ ok: true, version: "3.8.1", cached: true });
    const raw = join(scratch("og-launcher-raw-"), "model.glb");
    writeFileSync(raw, "mesh");
    // These literal pair strings are existing directories in another project:
    // scanning --project values as positional paths would select its wrong pin.
    for (const view of ["front", "right"]) {
      const pair = join(cwd, `${view}=concept.png`);
      mkdirSync(pair);
      writeFileSync(join(pair, "og-project.json"), JSON.stringify({ engine: "3.8.1" }));
    }
    const bakedArgs = ["bake", "textures", raw, "--project", "front=concept.png", "--project", "right=concept.png", "--json"];
    const baked = await run(ch, ch.dir, bakedArgs, cwd);
    expect(baked.result).toMatchObject({ ok: true, version: "3.8.0", args: bakedArgs });
    for (const args of [
      ["test", "--project"], ["test", "--project", "--json"],
      ["test", "--project", scratch("og-launcher-not-project-")],
      ["test", "--project", game, "--project", cwd],
    ]) {
      const failure = await run(ch, ch.dir, [...args, "--json"], cwd);
      expect(failure.code).toBe(1);
      expect(failure.result).toMatchObject({ ok: false, code: "usage" });
    }
  });

  test("only JSON marks projects; invalid pins never resolve a default and explicit install is independent", async () => {
    const ch = channel();
    ch.publish("3.5.0");
    await install(ch.c, "3.5.0");
    const game = scratch("og-identity-");
    const child = join(game, "src");
    mkdirSync(child);
    writeFileSync(join(game, "project.ts"), "throw new Error('must not execute');");
    writeFileSync(join(game, "project.ogt"), 'engine "0.0.1"');
    const outside = await run(ch, ch.dir, ["test", ".", "--json"], child);
    expect(outside.code).toBe(0);
    expect(outside.result).toMatchObject({ ok: true, version: "3.5.0" });
    const metadata = join(game, "og-project.json");
    const text = JSON.stringify({engine: "3.5.0"});
    writeFileSync(metadata, text);
    const pinned = await run(ch, ch.dir, ["test", ".", "--json"], child);
    expect(pinned.code).toBe(0);
    expect(readFileSync(metadata, "utf8")).toBe(text);
    for (const [body, code] of [
      ["{", "project_metadata_invalid"],
      [JSON.stringify({name: "Game"}), "no_pin"],
      [JSON.stringify({name: "Game", engine: "latest"}), "no_pin"],
      [JSON.stringify({name: "Game", engine: "dev.20261127.1"}), "no_pin"],
      [JSON.stringify({name: "Game", engine: "0.1.0-dev.1"}), "no_pin"],
      [JSON.stringify({name: "Game", engine: "3.5.0"}), "project_metadata_invalid"],
      [JSON.stringify({engine: "3.5.0", look: {$ogRef: "base/look/night"}}), "project_metadata_invalid"],
      [JSON.stringify({engine: "3.5.0", ui: {pack: "@themes/candy"}}), "project_metadata_invalid"],
      [JSON.stringify({version: 2, name: "Game", engine: "3.5.0"}), "project_metadata_invalid"],
    ]) {
      writeFileSync(metadata, body!);
      for (const args of [
        ["test", ".", "--json"], ["upgrade", ".", "--json"],
        ["engine", "install", "--json"], ["engine", "list", "--json"],
        ["engine", "path", "--json"], ["engine", "prune", "--json"],
      ]) {
        const invalid = await run(ch, ch.dir, args, child, {OG_ENGINE_VERSION: "3.5.0"});
        expect(invalid.code).toBe(1);
        expect(invalid.events).toEqual([{event: "error", code, message: expect.any(String), retryable: false}]);
      }
    }
    expect(installed(ch.c)).toEqual(["3.5.0"]);
    const explicit = await run(ch, ch.dir, ["engine", "install", "3.5.0", "--json"], child);
    expect(explicit.code).toBe(0);
    expect(explicit.events.at(-1)).toMatchObject({event: "installed", version: "3.5.0"});
  });

  test("offline --help and --version succeed without downloading when cache is empty", async () => {
    const ch = channel();
    const cwd = scratch("og-offline-");
    // Unreachable downloads path: any network/download attempt would fail.
    const unreachable = "http://127.0.0.1:1/never-reached";
    for (const args of [["--help", "--json"], ["--version", "--json"], ["-h"], ["-V"]]) {
      const res = await run(ch, unreachable, args, cwd);
      expect(res.code).toBe(0);
      expect(res.events).toEqual([]);
      expect(installed(ch.c)).toEqual([]);
    }
  });

  test("og create --name links @origingame/engine even when positional dir is omitted", async () => {
    const ch = channel();
    ch.publish("3.9.0");
    const cwd = scratch("og-create-name-");
    // Replace fake create.ts with one that writes og-project.json into the derived slug dir.
    const dist = await install(ch.c, "3.9.0", () => {});
    const fakeCreate = join(dist, "create/bin/create.ts");
    writeFileSync(
      fakeCreate,
      `#!/usr/bin/env bun
import { mkdirSync, utimesSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
const dir = resolve("sky-runner");
mkdirSync(dir, { recursive: true });
writeFileSync(dir + "/og-project.json", JSON.stringify({ engine: "3.9.0" }));
console.log(JSON.stringify({ ok: true, dir }));
`,
    );
    const res = await run(ch, ch.dir, ["create", "--name", "Sky Runner", "--engine", "3.9.0", "--no-prompt", "--json"], cwd);
    expect(res.code).toBe(0);
    expect(realpathSync(join(cwd, "sky-runner/node_modules/@origingame/engine"))).toBe(
      realpathSync(join(dist, "engine")),
    );
  });
});
