// release-dist's downloadable effect packs: the
// archive's bytes and entries, its place in manifest.json and SHA256SUMS,
// and the check that keeps packages/vfx-packs/ out of the engine archives.
import { afterAll, describe, expect, test } from "bun:test";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { finish, packNames, writeCreation, writeLooks, writePackArchives, writeWasmCapabilities, type Slot } from "./release-dist.ts";
import { packFiles as installedFiles } from "../packages/engine/src/node/pack.ts";
import { checkPacks, packFiles } from "./release-stage.ts";
import { createHash } from "node:crypto";
import { installers } from "../packages/launcher/build.ts";

const fixture = join(import.meta.dir, "../tests/fixtures/vfx-release");
const made: string[] = [];
const scratch = (prefix: string) => {
  const d = mkdtempSync(join(tmpdir(), prefix));
  made.push(d);
  return d;
};
afterAll(() => {
  for (const d of made) rmSync(d, { recursive: true, force: true });
});
delete process.env.OG_ENGINE_MINISIGN_KEY;

test("the size gate measures exactly the player module archived without debug names", () => {
  const dir = scratch("og-wasm-symbols-");
  const script = join(import.meta.dir, "../packages/engine/scripts/wasm-symbols.ts");
  const dist = join(dir, "dist");
  const symbols = join(dir, "symbols");
  const file = "web-publish/host.wasm";
  mkdirSync(join(dist, "web-publish"), { recursive: true });
  const header = [0, 97, 115, 109, 1, 0, 0, 0];
  const other = [0, 3, 1, 120, 42];
  const named = Buffer.from([...header, 0, 5, 4, 110, 97, 109, 101, ...other]);
  const player = join(dir, "player.wasm");
  writeFileSync(join(dist, file), named);
  execFileSync("bun", [script, "--strip", join(dist, file), player]);
  execFileSync("bun", [script, dist, symbols]);
  expect(readFileSync(join(symbols, file))).toEqual(named);
  expect(readFileSync(player)).toEqual(Buffer.from([...header, ...other]));
  expect(readFileSync(join(dist, file))).toEqual(readFileSync(player));
});

describe("vfx archives", () => {
  test("the shipped catalog checksums describe the installed effect sources and textures", () => {
    const packs = join(import.meta.dir, "../packages/vfx-packs");
    for (const name of packNames(packs)) {
      const dir = join(packs, name);
      const { files }: { files: { path: string; sha256: string }[] } = JSON.parse(readFileSync(join(dir, "assets.json"), "utf8"));
      const listed = new Map(files.map(f => [f.path, f.sha256]));
      for (const path of installedFiles(dir)) {
        if (path === "assets.json" || (path === "extension.json" && !listed.has(path))) continue;
        expect(listed.get(path), `${name}/${path}`).toBe(createHash("sha256").update(readFileSync(join(dir, path))).digest("hex"));
        listed.delete(path);
      }
      expect([...listed.keys()], name).toEqual([]);
    }
  });

  test("are named in manifest.json and listed in SHA256SUMS beside the engine archives", () => {
    const dir = scratch("og-vfx-release-");
    const vfx = writePackArchives(dir, "0.2.3", "vfx", fixture);
    const anim = writePackArchives(dir, "0.2.3", "anim", join(fixture, "anim"));
    const symbols = "origingame-engine-wasm-symbols-0.2.3.tgz";
    writeFileSync(join(dir, symbols), "matching named modules");
    // Modular WASM core + async capability sidecars in the engine package:
    // copied under wasm/, written to manifest.json's `wasm` section, and signed.
    const engine = scratch("og-wasm-caps-");
    mkdirSync(join(engine, "dist/web-publish/capabilities"), { recursive: true });
    mkdirSync(join(engine, "dist/av1"), { recursive: true });
    const coreBytes = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]);
    const lanesBytes = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 1]);
    const av1Bytes = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 3]);
    const coreHash = createHash("sha256").update(coreBytes).digest("hex");
    const lanesHash = createHash("sha256").update(lanesBytes).digest("hex");
    const av1Hash = createHash("sha256").update(av1Bytes).digest("hex");
    writeFileSync(join(engine, "dist/web-publish/origin-engine_bg.wasm"), coreBytes);
    writeFileSync(join(engine, "dist/web-publish/origin-engine-lanes_bg.wasm"), lanesBytes);
    writeFileSync(join(engine, "dist/av1/og-cap-av1.wasm"), av1Bytes);
    const wasmPack = writeWasmCapabilities(engine, dir, "0.2.3");
    expect(wasmPack.wasm).toEqual({
      core: `og-core.${coreHash.slice(0, 12)}.wasm`,
      lanesCore: `og-core-lanes.${lanesHash.slice(0, 12)}.wasm`,
      capabilities: {
        av1: `og-cap-av1.${av1Hash.slice(0, 12)}.wasm`,
      },
    });
    expect(wasmPack.files).toEqual([
      `wasm/og-cap-av1.${av1Hash.slice(0, 12)}.wasm`,
      `wasm/og-core-lanes.${lanesHash.slice(0, 12)}.wasm`,
      `wasm/og-core.${coreHash.slice(0, 12)}.wasm`,
    ]);
    expect(JSON.parse(readFileSync(join(engine, "dist/web-publish/capabilities/capabilities.json"), "utf8")).av1.base).toBe("https://origingame.ai/downloads/engine/0.2.3/wasm/");
    const drawn = drawLooks(dir, "0.2.3", "0".repeat(40));
    const defaultPreview = join(dir, "previews/realistic-default.webp");
    rmSync(defaultPreview);
    expect(drawn.looks).toThrow("no previews/realistic-default.webp");
    writeFileSync(defaultPreview, "realistic");
    const { looks, filled } = drawn.looks();
    const creation = writeCreation(dir, "0.2.3", { previews: filled });
    finish(dir, "0.2.3", "0".repeat(40), "2026-11-07T00:00:00.000Z", { vfx, anim }, { looks, creation, files: ["looks/catalogue.json", ...SLOTS.map((s) => s.path), "creation.json"] }, wasmPack.wasm);
    const manifest = JSON.parse(readFileSync(join(dir, "manifest.json"), "utf8"));
    expect(manifest.vfx).toEqual(vfx);
    const stride = readFileSync(join(dir, "anim/stride.tar.gz"));
    expect(manifest.anim).toEqual({ stride: {
      url: "https://origingame.ai/downloads/engine/0.2.3/anim/stride.tar.gz",
      sha256: sha(stride), size: stride.length, version: "1.0.0", minEngine: "0.1.0",
    } });
    expect(manifest.wasm).toEqual(wasmPack.wasm);
    // The shape a platform reads (AGENTS.md §Ownership, RFC-01 §6 manifest.json v2).
    expect(Object.keys(manifest).sort()).toEqual(["anim", "checksums", "creation", "looks", "releasedAt", "revision", "signature", "targets", "version", "vfx", "wasm"]);
    // Origin reads looks.catalogue and looks.previews.<slug>.
    expect(manifest.looks).toEqual({
      catalogue: { url: "https://origingame.ai/downloads/engine/0.2.3/looks/catalogue.json", sha256: expect.stringMatching(/^[0-9a-f]{64}$/), size: expect.any(Number) },
      previews: {
        neon: { url: "https://origingame.ai/downloads/engine/0.2.3/previews/neon.webp", sha256: sha("neon"), size: 4, engine: "0.2.3" },
        pixel: { url: "https://origingame.ai/downloads/engine/0.2.3/previews/pixel.webp", sha256: sha("pix"), size: 3, engine: "0.2.3" },
        "pixel.8bit": { url: "https://origingame.ai/downloads/engine/0.2.3/previews/pixel.8bit.webp", sha256: sha("8bit"), size: 4, engine: "0.2.3" },
      },
    });
    // The default preview is the creation document's alone, not a catalogue preset.
    expect(manifest.creation).toEqual({ url: "https://origingame.ai/downloads/engine/0.2.3/creation.json", sha256: sha(readFileSync(join(dir, "creation.json"))), size: statSync(join(dir, "creation.json")).size });
    expect(JSON.parse(readFileSync(join(dir, "creation.json"), "utf8")).previews["previews/realistic-default.webp"]).toEqual({ url: "https://origingame.ai/downloads/engine/0.2.3/previews/realistic-default.webp", sha256: sha("realistic"), size: 9, engine: "0.2.3" });
    expect(manifest).toMatchObject({ version: "0.2.3", checksums: "SHA256SUMS", signature: "SHA256SUMS.minisig" });
    expect(manifest).not.toHaveProperty("symbols");
    const sums = readFileSync(join(dir, "SHA256SUMS"), "utf8");
    expect(sums).not.toContain(symbols);
    expect(sums).toContain(`${vfx["spark-pack"]!.sha256}  vfx/spark-pack.tar.gz\n`);
    expect(sums).toContain(`${sha(stride)}  anim/stride.tar.gz\n`);
    expect(sums).toContain(`${coreHash}  wasm/og-core.${coreHash.slice(0, 12)}.wasm\n`);
    expect(sums).toContain(`${av1Hash}  wasm/og-cap-av1.${av1Hash.slice(0, 12)}.wasm\n`);
    expect(sums).toContain("  manifest.json\n");
    expect(sums).toContain(`${manifest.looks.catalogue.sha256}  looks/catalogue.json\n`);
    expect(sums).toContain(`${sha("pix")}  previews/pixel.webp\n`);
    for (const f of ["previews/pixel.8bit.webp", "previews/realistic-default.webp", "creation.json"]) expect(sums).toContain(`  ${f}\n`);
    // Every version carries its own launcher installers.
    for (const f of ["install.sh", "install.ps1"]) expect(sums).toContain(`${sha(readFileSync(join(dir, f)))}  ${f}\n`);
    // Every line verifies from the version's directory, as publish checks them.
    // Git Bash on Windows has sha256sum, and shasum only as a Perl script.
    const check = process.platform === "win32" ? ["sha256sum", "-c", "SHA256SUMS"] : ["shasum", "-a", "256", "-c", "SHA256SUMS"];
    expect(spawnSync(check[0]!, check.slice(1), { cwd: dir }).status).toBe(0);
  });
});

const sha = (s: string | Buffer) => createHash("sha256").update(s).digest("hex");
const LINUX = { og: sha("og"), addon: sha("addon") };
/** The slots of a version: the engine default, two looks and a variant, with their bytes. */
const SLOTS: (Slot & { bytes: string })[] = [
  { path: "previews/realistic-default.webp", kind: "default", bytes: "realistic" },
  { path: "previews/pixel.webp", kind: "look", look: "pixel", bytes: "pix" },
  { path: "previews/pixel.8bit.webp", kind: "variant", look: "pixel", variant: "8bit", bytes: "8bit" },
  { path: "previews/neon.webp", kind: "look", look: "neon", bytes: "neon" },
];
/** A version directory with its previews as scripts/release.sh previews leaves them, and an engine package with a catalogue. */
function drawLooks(dir: string, version: string, revision: string) {
  const engine = scratch("og-looks-engine-");
  mkdirSync(join(engine, "knowledge/looks"), { recursive: true });
  const catalogue = `${JSON.stringify({ styles: [{ slug: "pixel", preview: "previews/pixel.webp" }, { slug: "neon", preview: "previews/neon.webp" }] }, null, 2)}\n`;
  writeFileSync(join(engine, "knowledge/looks/catalogue.json"), catalogue);
  for (const s of SLOTS) {
    mkdirSync(join(dir, s.path, ".."), { recursive: true });
    writeFileSync(join(dir, s.path), s.bytes);
  }
  const record = { engine: version, revision, dirty: false, tier: "vulkan", ...LINUX, previews: Object.fromEntries(SLOTS.map((s) => [s.path, { sha256: sha(s.bytes), size: s.bytes.length }])) };
  const write = (r: object) => writeFileSync(join(dir, "looks-render.json"), JSON.stringify(r));
  write(record);
  return { engine, catalogue, record, write, looks: () => writeLooks(dir, version, revision, engine, LINUX, SLOTS) };
}

test("archive pins a clean pack without modifying it or using the production key", () => {
  const root = scratch("og-dev-archive-");
  symlinkSync(import.meta.dir, join(root, "scripts"), "dir");
  const base = "0.2.9";
  const revision = execFileSync("git", ["rev-parse", "HEAD"], { cwd: import.meta.dir, encoding: "utf8" }).trim();
  const version = `${base}+${revision}`;
  const packs = join(root, "dist/release", base);
  const out = join(root, "dist/release", version);
  mkdirSync(packs, { recursive: true });
  const pack = (file: string, entries: Record<string, string>) => {
    for (const [name, bytes] of Object.entries(entries)) {
      const path = join(root, "package", name);
      mkdirSync(join(path, ".."), { recursive: true });
      writeFileSync(path, bytes);
    }
    execFileSync("tar", ["-czf", file, "-C", root, "package"]);
    rmSync(join(root, "package"), { recursive: true });
  };
  // Supply the third-party checker locally rather than depending on npm.
  pack(join(root, "checker.tgz"), { tsrs: "checker" });
  writeFileSync(join(root, "bunfig.toml"), 'preload = ["./registry.ts"]\n');
  writeFileSync(join(root, "registry.ts"), `
    const bytes = await Bun.file("checker.tgz").bytes();
    const integrity = "sha256-" + new Bun.CryptoHasher("sha256").update(bytes).digest("base64");
    globalThis.fetch = async url => url === "fixture" ? new Response(bytes) : Response.json({versions: {test: {dist: {integrity, tarball: "fixture"}}}});
  `);
  for (const file of packFiles(base, "linux-x64")) writeFileSync(join(packs, file), file);
  const metadata = JSON.stringify({ engine: base });
  const knowledge = (file: string) => readFileSync(join(import.meta.dir, "../packages/knowledge", file), "utf8");
  pack(join(packs, `origingame-engine-${base}.tgz`), {
    "package.json": JSON.stringify({ name: "@origingame/engine", version: base, optionalDependencies: { "@tsrs/linux-x64-gnu": "test" } }),
    "knowledge/scripts/lib.ts": knowledge("scripts/lib.ts"), "knowledge/knowledge.json": knowledge("knowledge.json"),
    "knowledge/api.tsv": [
      "# og api index 7: fixture",
      "doc\twire\tmodule\twire\t1,2,3,4,5\t1:AA==\t数据\\tvalues\tfirst\\nsecond\\\\n\\q",
      "doc\tencode\tfunction\twire\t1,2,3,4,5\t1:AA==\t\tencode(value)",
      "term\twire\t0",
    ].join("\r\n"),
    "knowledge/scaffold/origin-engine.json": JSON.stringify({ engine: { version: base }, template: { version: base } }),
    "knowledge/scaffold/distribution.json": '{"files":[]}', "knowledge/scaffold/template/og-project.json": metadata,
    ...Object.fromEntries([
      "knowledge/scaffold/template/project.ts", "knowledge/vfx/catalogue.json", "knowledge/looks/catalogue.json", "knowledge/scripts/brief.ts",
      "knowledge/scripts/creation.ts", "styles/shared/LICENSES.md", "styles/shared/InstrumentSans-Regular.ttf", "styles/cjk/NotoSansSC-Regular.ttf",
      "fonts/font", "src/node/run.ts", "types/index.d.ts", "dist/web/origin-engine.js", "dist/web/origin-engine_bg.wasm",
      "dist/web-publish/origin-engine.js", "dist/web-publish/origin-engine_bg.wasm", "dist/web-publish/origin-engine-lanes_bg.wasm",
      "dist/web-publish/origin-engine-lanes.js", "dist/web-publish/snippets/script.js",
    ].map(file => [file, file])),
  });
  pack(join(packs, `origingame-engine-linux-x64-${base}.tgz`), { og: "og", "origin-engine.node": "addon" });
  pack(join(packs, `origingame-create-game-${base}.tgz`), {
    "package.json": JSON.stringify({ version: base }), "bin/create.ts": "create", "template/og-project.json": metadata, "template/project.ts": "project",
  });
  const art = join(root, "art");
  mkdirSync(art);
  writeFileSync(join(art, "og-paint"), "paint");
  const archive = () => spawnSync("bash", ["scripts/release.sh", "archive", version, "--art-tools", art], {
    cwd: root, encoding: "utf8", env: { ...process.env, OG_ENGINE_MINISIGN_KEY: "do not use" },
  });
  const record = join(packs, "pack-linux-x64.json");
  execFileSync(process.execPath, [join(import.meta.dir, "release-stage.ts"), "record", "--dir", packs, "--version", base, "--revision", revision, "--target", "linux-x64", "--elapsed", "1"], { cwd: import.meta.dir });
  const original = readFileSync(record, "utf8");
  writeFileSync(record, JSON.stringify({ ...JSON.parse(original), revision: "0".repeat(40) }));
  expect(archive().stderr).toContain("pack identity differs");
  writeFileSync(record, JSON.stringify({ ...JSON.parse(original), dirty: true }));
  expect(archive().stderr).toContain("require clean packs");
  writeFileSync(record, original);
  writeFileSync(join(out, `origin-engine-${version}-aarch64-apple-darwin.tar.gz`), "stale archive");
  const result = archive();
  expect(result.stderr).toBe("");
  expect(result.status).toBe(0);
  expect(existsSync(join(out, "SHA256SUMS.minisig"))).toBe(false);
  expect(readFileSync(record, "utf8")).toBe(original);
  checkPacks(packs, base, revision, ["linux-x64"]);
  expect(existsSync(join(packs, "manifest.json"))).toBe(false);
  const name = `origin-engine-${version}-x86_64-unknown-linux-gnu`;
  const key = `${revision}/x86_64-unknown-linux-gnu.tar.gz`;
  execFileSync("tar", ["-xzf", join(out, key), "-C", root]);
  const json = (file: string) => JSON.parse(readFileSync(join(root, name, file), "utf8"));
  expect(json("origin-engine.json")).toMatchObject({ engine: { version }, build: { version, revision, ...LINUX } });
  expect(json("engine/package.json").version).toBe(version);
  for (const file of ["types/index.d.ts", "dist/web/origin-engine_bg.wasm", "dist/web-publish/origin-engine_bg.wasm"]) {
    expect(readFileSync(join(root, name, "engine", file), "utf8")).toBe(file);
  }
  for (const dir of ["overlay", "create/template", "engine/knowledge/scaffold/template"]) expect(json(`${dir}/og-project.json`)).toEqual({ engine: version });
  const entry = (file: string) => ({ url: `https://origin-engine-builds.s3.bhs.io.cloud.ovh.net/${file}`, sha256: sha(readFileSync(join(out, file))) });
  const build = readFileSync(join(out, revision, "build.json"), "utf8");
  expect(readFileSync(join(out, "main/latest.json"), "utf8")).toBe(build);
  const pointer = JSON.parse(build);
  const tools = `${revision}/art-tools-x86_64-unknown-linux-gnu.tar.gz`;
  const docs = `${revision}/engine-docs-v1.json`;
  expect(JSON.parse(readFileSync(join(out, docs), "utf8"))).toEqual({ version, revision, builtAt: pointer.builtAt, entries: [
    { name: "wire", kind: "module", module: "wire", summary: "数据\tvalues", body: "first\nsecond\\n\\q" },
    { name: "encode", kind: "function", module: "wire", summary: "", body: "encode(value)" },
  ] });
  expect(pointer).toEqual({ version, revision, builtAt: new Date(pointer.builtAt).toISOString(), targets: { "x86_64-unknown-linux-gnu": entry(key) },
    installer: entry(`${revision}/install.sh`), artTools: { "x86_64-unknown-linux-gnu": entry(tools) }, docs: entry(docs) });
  expect(readFileSync(join(out, revision, "install.sh"), "utf8")).toBe(installers().sh);
  expect(execFileSync("tar", ["-tzf", join(out, tools)], { encoding: "utf8" })).toBe("og-paint\n");
}, 20000);

test("private staging round-trips all hosts and rejects a wrong commit or corrupt payload", async () => {
  const source = scratch("og-stage-source-");
  const dest = scratch("og-stage-dest-");
  const version = "0.2.9";
  const revision = execFileSync("git", ["rev-parse", "HEAD"], { cwd: import.meta.dir, encoding: "utf8" }).trim();
  const targets = ["linux-x64", "darwin-arm64", "win32-x64"];
  const objects = new Map<string, Uint8Array>();
  const server = Bun.serve({
    port: 0,
    async fetch(req) {
      if (req.headers.get("authorization") !== "Bearer test-staging-only") return new Response(null, { status: 401 });
      const path = new URL(req.url).pathname;
      if (req.method === "PUT") {
        const bytes = new Uint8Array(await req.arrayBuffer());
        if (sha(Buffer.from(bytes)) !== req.headers.get("x-content-sha256")) return new Response(null, { status: 400 });
        objects.set(path, bytes);
        return new Response(null, { status: 201 });
      }
      return new Response(objects.get(path) ?? null, { status: objects.has(path) ? 200 : 404 });
    },
  });
  const cli = async (verb: string, dir: string, extra: string[] = [], token = "test-staging-only") => {
    const p = Bun.spawn([process.execPath, join(import.meta.dir, "release-stage.ts"), verb, "--version", version,
      "--revision", revision, "--dir", dir, ...extra], {
      cwd: join(import.meta.dir, ".."), stdout: "pipe", stderr: "pipe",
      env: { ...process.env, OG_ENGINE_STAGING_URL: `http://127.0.0.1:${server.port}`, OG_ENGINE_STAGING_TOKEN: token },
    });
    const [exit, stderr] = await Promise.all([p.exited, new Response(p.stderr).text()]);
    return { exit, stderr };
  };
  try {
    const names = targets.map((t) => `origingame-engine-${t}-${version}.tgz`).concat([
      `origingame-engine-${version}.tgz`, `origingame-create-game-${version}.tgz`,
      `origingame-engine-wasm-symbols-${version}.tgz`, "NOTES.md",
    ]);
    for (const name of names) writeFileSync(join(source, name), `distinct bytes of ${name}`);
    for (const target of targets) {
      expect((await cli("record", source, ["--target", target, "--elapsed", "37", "--dirty"])).exit).toBe(0);
      expect((await cli("push", source, ["--target", target])).exit).toBe(0);
    }
    expect((await cli("pull", dest, [], "wrong-token")).stderr).toContain("401");
    expect((await cli("pull", dest)).exit).toBe(0);
    for (const name of names) expect(readFileSync(join(dest, name))).toEqual(readFileSync(join(source, name)));
    const path = `/${version}/${revision}/darwin-arm64/pack.json`;
    const original = objects.get(path)!;
    const record = JSON.parse(new TextDecoder().decode(original));
    record.revision = "f".repeat(40);
    objects.set(path, new TextEncoder().encode(JSON.stringify(record)));
    expect((await cli("pull", dest)).stderr).toContain("pack identity differs");
    objects.set(path, original);
    objects.set(`/${version}/${revision}/darwin-arm64/origingame-engine-darwin-arm64-${version}.tgz`, new TextEncoder().encode("corrupt"));
    expect((await cli("pull", dest)).stderr).toContain("staging sha256 or size mismatch");
  } finally {
    server.stop(true);
  }
});

test("publication is pinnable without installs; verification submits byte-bound evidence separately", async () => {
  const dir = scratch("og-publish-");
  const version = "0.1.0";
  const manifest = JSON.stringify({ version });
  const sums = `${sha(manifest)}  manifest.json\n`;
  writeFileSync(join(dir, "manifest.json"), manifest);
  writeFileSync(join(dir, "SHA256SUMS"), sums);
  writeFileSync(join(dir, "SHA256SUMS.minisig"), "fixture signature");
  const requests: { method: string; path: string; body: string }[] = [];
  const server = Bun.serve({
    port: 0,
    async fetch(req) {
      if (req.headers.get("authorization") !== "Bearer fixture-publisher" && req.method !== "GET") return new Response(null, { status: 401 });
      if (req.method === "GET") return new Response(null, { status: 404 });
      requests.push({ method: req.method, path: new URL(req.url).pathname, body: await req.text() });
      return Response.json({ version, latest: false });
    },
  });
  const cli = async (...args: string[]) => {
    const p = Bun.spawn([process.execPath, join(import.meta.dir, "release-publish.ts"), dir, "--version", version, ...args], {
      stdout: "pipe", stderr: "pipe",
      env: { ...process.env, OG_ENGINE_UPLOAD_URL: `http://127.0.0.1:${server.port}`, OG_PLATFORM_ENGINE_UPLOAD_TOKEN: "fixture-publisher" },
    });
    const [code, stderr] = await Promise.all([p.exited, new Response(p.stderr).text()]);
    return { code, stderr };
  };
  try {
    expect((await cli()).code).toBe(0);
    expect(requests.filter((r) => r.method === "POST").map((r) => r.path)).toEqual(["/0.1.0/publish"]);
    requests.length = 0;
    const host = { at: "2026-11-29T00:00:00.000Z", platform: "linux-x64", source: "archives" };
    const container = { ...host, platform: "linux-x64 (container)" };
    const previews = { engine: version, revision: "a".repeat(40), dirty: false, tier: "vulkan", ...LINUX, previews: { "previews/default.webp": { sha256: sha("preview"), size: 7 } } };
    writeFileSync(join(dir, "looks-render.json"), JSON.stringify(previews));
    const record = { version, revision: previews.revision, dirty: false, looks: true, verified: { host } };
    writeFileSync(join(dir, "release.json"), JSON.stringify(record));
    const evidence = "https://example.com/reviews/vulkan-and-webgpu";
    expect((await cli("--frames", evidence)).stderr).toContain("host/container install receipts");
    expect(requests).toEqual([]);
    writeFileSync(join(dir, "release.json"), JSON.stringify({ ...record, verified: { host, container } }));
    expect((await cli("--frames", evidence)).code).toBe(0);
    expect(requests).toHaveLength(1);
    expect(requests[0]!.path).toBe("/0.1.0/verify");
    expect(JSON.parse(requests[0]!.body)).toEqual({ checksums: sha(sums), host, container, previews, frames: { at: expect.any(String), evidence } });
  } finally {
    server.stop(true);
  }
});
