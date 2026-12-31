// The download channel's files of one version:
// per target an archive `origin-engine-<v>-<target>.tar.gz` of the dist
// layout, then `manifest.json`, the launcher's `install.sh` and
// `install.ps1`, `SHA256SUMS` over all of them
// (what the platform's upload takes) and `SHA256SUMS.minisig`.
//
//   bun scripts/release-dist.ts <dir> --version <v> [--registry] [--revision <sha>] [--targets <t,...>]
//   bun scripts/release-dist.ts <dir> --version <x.y.z+sha> [--targets <t,...>] [--art-tools <dir>]
//   bun scripts/release-dist.ts <dir> --version <v> --sign    the files beside the archives again, and the signature,
//                                                               over the archives in place (they must be the ones
//                                                               SHA256SUMS names: the install test's passes stand)
//
// For x.y.z+<commit>, <dir> is a separate output directory. Read the packs
// from its sibling x.y.z/ and emit a self-contained build under <commit>/:
// the archives <target>.tar.gz, engine-docs-v1.json, the launcher's install.sh and install.ps1, with
// `--art-tools <dir>` art-tools-<target>.tar.gz (the dir's files at its root),
// and build.json, which main/latest.json copies:
// {version, revision, builtAt, targets: {<target>: {url, sha256}},
//  installer: {url, sha256}, windowsInstaller: {url, sha256}, artTools: {<target>: {url, sha256}}, docs: {url, sha256}}.
// Otherwise <dir> (dist/release/<v>/) holds the npm-shaped tarballs packages/engine's
// pack.sh writes: origingame-engine-<v>.tgz, origingame-engine-<platform>-<v>.tgz
// (linux-x64 from the orb, darwin-arm64 from its Mac satellite, win32-x64 from
// studio-win) and origingame-create-game-<v>.tgz.
// Private staging carries these intermediates and each host's pack record;
// only assembled archives reach the public channel. `--registry` first downloads
// versions previously published to npm, each checked against its
// integrity there, so a backfilled archive carries the bytes that version
// shipped with. tsrs (`og check`'s checker, a third-party npm package) comes
// from the registry at the version the engine package's optionalDependencies
// name, integrity-checked too. So does Dawn (npm's webgpu, what
// `og test --host web --capture` draws with) at the version its
// devDependencies name: an archive carries its own platform's build alone.
//
// An archive is made for every target whose platform tarball is in <dir>
// (`--targets` restricts them). Its root directory
// `origin-engine-<v>-<target>/` is the layout the runner, `og` and
// origin-agent's engine_scaffold read, usable unpacked with no npm:
//
//   origin-engine.json   the scaffold overlay's origin-engine.json + build {package, version, revision, target, triple,
//                        og, addon, wasm, wasmPublish, wasmLanes}; `target` is the node platform
//                        (linux-x64, darwin-arm64, win32-x64), `triple` the archive's target
//   overlay/             the engine knowledge's game-scaffold/origin-engine-ts
//   files/<path>         the overlay's distribution.json binaries, from create-game's template/, sha256-verified
//   bin/og, bin/og.exe   the og tool
//   engine/              @origingame/engine as packed, with native/origin-engine.<platform>.node
//   create/              @origingame/create-game as packed (`og create` runs its bin/create.ts, which reads engine/knowledge's brief.ts)
//   engine/vendor/webgpu/<platform>/      Dawn for this platform, with its licence (web-headless.ts's resolveBundledWebgpu finds it)
//   node_modules/@tsrs/<tsrs platform>/   the type checker og check and og api gen find beside the engine
//
// Beside the target archives, of a release or of a build of main, one archive per downloadable vfx or anim pack:
// every packages/<kind>-packs/<name>/
// with an extension.json, at the version's revision, as `<kind>/<name>.tar.gz`
// (root directory `<name>/`, no preview/, the same bytes on every build:
// packages/engine/src/node/pack.ts's packArchive), named in manifest.json's
// corresponding section and listed in SHA256SUMS; a build of main, unsigned, lists
// them in its engine/packs.json instead. No target archive carries packs
// (checkPacksOutside).
//
// Beside them, the look catalogue and its previews:
// `looks/catalogue.json`, the engine package's
// knowledge/looks/catalogue.json byte for byte, and `previews/<slug>.webp`
// for each of its styles, which `scripts/release.sh previews` drew on the GPU
// host with this version's own linux-x64 og and addon (render.ts --gpu) and
// recorded in `looks-render.json`. Archiving refuses previews that record
// names another version, commit, og or addon, a tier other than the
// recording tier (vulkan), or files whose bytes it did not record: a version
// never ships previews it did not draw. Named in manifest.json's `looks`
// and listed in SHA256SUMS; a backfill (--registry) has none.
//
// The local record `release.json` (the commit, whether the tree was dirty,
// the source, and the install test's passes) stays beside them for
// `scripts/release.sh publish` to read; it is not uploaded.
//
// Signing (the owner, 2026-11-05): OG_ENGINE_MINISIGN_KEY, the project
// secret of origingame/origin-engine holding the unencrypted minisign secret
// key file's content, written to a 0600 temporary file for minisign and
// removed after; never a key file in the repository. Without it SHA256SUMS
// stays unsigned and publish refuses it. The signature is checked after
// signing against the engine's release key (minisign.ts's ENGINE_PUBKEY;
// OG_ENGINE_MINISIGN_PUBKEY overrides it for a test key).

import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, cpSync, existsSync, linkSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { BUILD_PACKS, MAX_ARCHIVE, archivePath, packArchive, type PackEntry, type PackKind, type PackSections } from "../packages/engine/src/node/pack.ts";
import { prepareAnimations } from "./anim-pack.ts";
import { installers } from "../packages/launcher/build.ts";
import { BUILDS, ENGINE_PUBKEY } from "../packages/engine/src/node/minisign.ts";
import { ENGINE_PIN_RE, VERSION_RE } from "../packages/launcher/og.ts";
import { checkPacks, recordName, type PackRecord } from "./release-stage.ts";
import { CAPABILITY_NAMES, type CapabilityName, type WasmManifest } from "../packages/engine/src/web/capabilities.ts";

export const TARGETS = {
  "x86_64-unknown-linux-gnu": { platform: "linux-x64", tsrs: "linux-x64-gnu", dawn: "linux-x64", exe: "og" },
  "aarch64-apple-darwin": { platform: "darwin-arm64", tsrs: "darwin-arm64", dawn: "darwin-universal", exe: "og" },
  "x86_64-pc-windows-msvc": { platform: "win32-x64", tsrs: "win32-x64", dawn: "win32-x64", exe: "og.exe" },
} as const;
export type Target = keyof typeof TARGETS;
/** A concrete x.y.z publication. */
export { VERSION_RE };
import { DOWNLOADS } from "../packages/engine/src/node/minisign.ts";
export { DOWNLOADS };
const OVERLAY = "game-scaffold/origin-engine-ts";
const ROOT = resolve(import.meta.dir, "..");
const REGISTRY = "https://registry.npmjs.org";

export const archiveName = (v: string, t: Target) => `origin-engine-${v}-${t}.tar.gz`;
const sha256 = (path: string) => createHash("sha256").update(readFileSync(path)).digest("hex");
const say = (s: string) => process.stdout.write(`release-dist: ${s}\n`);

function die(why: string): never {
  process.stderr.write(`release-dist: ${why}\n`);
  process.exit(1);
}

interface RegistryVersion {
  version: string;
  dist: { tarball: string; integrity: string };
  optionalDependencies?: Record<string, string>;
}

async function registryDoc(name: string): Promise<{ versions: Record<string, RegistryVersion>; time: Record<string, string> }> {
  const r = await fetch(`${REGISTRY}/${name.replace("/", "%2f")}`);
  if (!r.ok) die(`the registry answered ${r.status} for ${name}`);
  return (await r.json()) as { versions: Record<string, RegistryVersion>; time: Record<string, string> };
}

/** Downloads `name@version`'s tarball to `to` unless it is there with the registry's integrity. */
async function fetchTarball(name: string, version: string, to: string): Promise<RegistryVersion> {
  const doc = await registryDoc(name);
  const meta = doc.versions[version] ?? die(`${name}@${version} is not on the registry`);
  const [alg, want] = meta.dist.integrity.split("-", 2) as [string, string];
  const ok = (p: string) => existsSync(p) && createHash(alg).update(readFileSync(p)).digest("base64") === want;
  if (!ok(to)) {
    const r = await fetch(meta.dist.tarball);
    if (!r.ok) die(`downloading ${meta.dist.tarball}: ${r.status}`);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, new Uint8Array(await r.arrayBuffer()));
    if (!ok(to)) die(`${meta.dist.tarball} does not match the registry's integrity ${meta.dist.integrity}`);
    say(`downloaded ${name}@${version} (${statSync(to).size} bytes, ${meta.dist.integrity.slice(0, 20)}…)`);
  }
  return meta;
}

/** Unpacks an npm tarball's `package/` into `to` (replacing it). */
function unpackTgz(tgz: string, to: string) {
  rmSync(to, { recursive: true, force: true });
  mkdirSync(dirname(to), { recursive: true });
  const tmp = mkdtempSync(join(dirname(to), ".unpack-"));
  execFileSync("tar", ["-xzf", tgz, "-C", tmp], { stdio: ["ignore", "ignore", "inherit"] });
  const inner = readdirSync(tmp);
  if (inner.length !== 1) die(`${tgz} holds ${inner.join(", ")}, not one package directory`);
  renameSync(join(tmp, inner[0]!), to);
  rmSync(tmp, { recursive: true, force: true });
}

function git(...a: string[]): string {
  return execFileSync("git", a, { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
}

/** The commit a version was built from, when no pack record is available. */
function revisionOf(version: string): string {
  try {
    return git("rev-parse", `v${version}^{commit}`);
  } catch {}
  die(`no tag v${version}: pass --revision <sha>`);
}

interface Layout {
  package: string;
  version: string;
  revision: string;
  target: string;
  triple: Target;
  og: string;
  addon: string;
  wasm: string;
  wasmPublish: string;
  wasmLanes: string;
}

// Match og-idl/search.rs: only summary and body are escaped, in a single pass.
function unescapeTsv(value: string): string {
  return value.replace(/\\(.|$)/gsu, (pair, escaped) => {
    if (!escaped) throw new Error("api.tsv: dangling escape");
    return escaped === "n" ? "\n" : escaped === "t" ? "\t" : escaped === "\\" ? "\\" : pair;
  });
}

export function writeEngineDocs(dir: string, engine: string, { version, revision, builtAt }: { version: string; revision: string; builtAt: string }) {
  const lines = readFileSync(join(engine, "knowledge/api.tsv"), "utf8").split(/\r?\n/);
  if (lines[0]?.split(":")[0] !== "# og api index 7") throw new Error("unsupported api.tsv index");
  const entries = [];
  for (const line of lines) {
    if (!line.startsWith("doc\t")) continue;
    const [, name, kind, module, , vector, summary = "", body = ""] = line.split("\t");
    if (vector === undefined) throw new Error("api.tsv: incomplete doc");
    entries.push({ name, kind, module, summary: unescapeTsv(summary), body: unescapeTsv(body) });
  }
  if (!entries.length) throw new Error("api.tsv: no docs");
  writeFileSync(join(dir, "engine-docs-v1.json"), `${JSON.stringify({ version, revision, builtAt, entries })}\n`);
}

/** Retarget only unpacked copies, before knowledge generates the overlay and root manifest. */
function pinDevelopment(common: string, version: string) {
  const scaffold = "engine/knowledge/scaffold";
  for (const file of ["engine/package.json", "create/package.json", "create/template/og-project.json", `${scaffold}/template/og-project.json`, `${scaffold}/origin-engine.json`]) {
    const path = join(common, file);
    const doc = JSON.parse(readFileSync(path, "utf8"));
    if (file.endsWith("og-project.json")) doc.engine = version;
    else if (file.endsWith("origin-engine.json")) {
      doc.engine.version = version;
      doc.template.version = version;
    } else {
      doc.version = version;
      if (doc.dependencies?.["@origingame/create-game"]) doc.dependencies["@origingame/create-game"] = version;
    }
    writeFileSync(path, `${JSON.stringify(doc, null, 2)}\n`);
  }
  for (const file of ["engine/types/index.d.ts", "engine/dist/web/origin-engine.js", "engine/dist/web-publish/origin-engine.js"]) {
    if (!existsSync(join(common, file))) die(`development archive lacks ${file}`);
  }
}

/** Writes the scaffold overlay of an unpacked engine package (its knowledge, through its own lib.ts) into `to`. */
async function writeOverlay(engine: string, to: string) {
  const lib = join(engine, "knowledge/scripts/lib.ts");
  if (!existsSync(lib)) die(`${engine} carries no knowledge/scripts/lib.ts`);
  const { defaultRoots, payload } = (await import(lib)) as {
    defaultRoots(pkg: string): unknown;
    payload(roots: unknown): { path: string; bytes: Uint8Array; symlink: boolean }[];
  };
  const prefix = `${OVERLAY}/`;
  let n = 0;
  for (const f of payload(defaultRoots(join(engine, "knowledge")))) {
    if (f.symlink || !f.path.startsWith(prefix)) continue;
    const out = join(to, f.path.slice(prefix.length));
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, f.bytes);
    n++;
  }
  for (const file of ["og-project.json", "project.ts"]) {
    if (!existsSync(join(to, file))) die(`the engine's knowledge has no ${OVERLAY}/${file} (${n} files under it)`);
  }
}

/** Copies a directory tree as it is, without .DS_Store. */
function copyTree(from: string, to: string) {
  cpSync(from, to, { recursive: true, filter: (p) => basename(p) !== ".DS_Store" });
}

/** Keep every asset path, but store identical bytes once in tar and on disk. */
export function deduplicateAssets(root: string): number {
  const first = new Map<string, string>();
  let saved = 0;
  const walk = (directory: string) => {
    if (!existsSync(directory)) return;
    for (const entry of readdirSync(directory, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.isFile()) {
        const stat = statSync(path);
        if (!stat.size) continue;
        const key = `${stat.mode & 0o777}:${sha256(path)}`;
        const original = first.get(key);
        if (original) {
          rmSync(path);
          linkSync(original, path);
          saved += stat.size;
        } else first.set(key, path);
      }
    }
  };
  for (const directory of ["engine/fonts", "engine/styles", "create/template", "engine/knowledge/scaffold", "overlay", "files"]) walk(join(root, directory));
  return saved;
}

/** The layout's required parts, as origin-agent's readEngineLayout checks them. */
export function checkLayout(dir: string, t: Target): void {
  const { platform, tsrs, exe } = TARGETS[t];
  const need = [
    `bin/${exe}`,
    "origin-engine.json",
    "overlay/og-project.json",
    "overlay/project.ts",
    "engine/package.json",
    "engine/src/node/run.ts",
    "engine/knowledge/knowledge.json",
    "engine/knowledge/scripts/lib.ts",
    "engine/knowledge/scripts/brief.ts",
    "engine/knowledge/scripts/creation.ts",
    "engine/knowledge/looks/catalogue.json",
    "engine/styles/shared/LICENSES.md",
    "engine/styles/shared/InstrumentSans-Regular.ttf",
    "engine/styles/cjk/NotoSansSC-Regular.ttf",
    "engine/dist/web-publish/origin-engine_bg.wasm",
    "engine/dist/web-publish/origin-engine-lanes_bg.wasm",
    "engine/dist/web-publish/origin-engine-lanes.js",
    `engine/native/origin-engine.${platform}.node`,
    "create/bin/create.ts",
    "create/template/og-project.json",
    "create/template/project.ts",
    ...(tsrs ? [`node_modules/@tsrs/${tsrs}/${exe === "og.exe" ? "tsrs.exe" : "tsrs"}`] : []),
  ];
  const missing = need.filter((p) => !existsSync(join(dir, p)));
  for (const d of ["engine/dist/web-publish/snippets", "engine/fonts"]) if (!statSync(join(dir, d), { throwIfNoEntry: false })?.isDirectory()) missing.push(`${d}/`);
  if (missing.length) die(`${dir} lacks ${missing.join(", ")}`);
}

/** The downloadable packs in `packs`: each subdirectory with an extension.json, sorted. */
export function packNames(packs: string): string[] {
  if (!existsSync(packs)) return [];
  return readdirSync(packs, { withFileTypes: true })
    .filter((e) => e.isDirectory() && existsSync(join(packs, e.name, "extension.json")))
    .map((e) => e.name)
    .sort();
}

/** Replace `<dir>/<kind>/` and return its manifest section. */
export function writePackArchives(dir: string, version: string, kind: PackKind, packs: string): Record<string, PackEntry> {
  rmSync(join(dir, kind), { recursive: true, force: true });
  const out: Record<string, PackEntry> = {};
  const commit = version.split("+")[1];
  const base = commit ? `${BUILDS}/${commit}` : `${DOWNLOADS}/${version}`;
  for (const name of packNames(packs)) {
    const m = JSON.parse(readFileSync(join(packs, name, "extension.json"), "utf8")) as { kind?: string; name?: string; version?: string; minEngine?: string };
    if (m.kind !== kind || m.name !== name || !/^\d+\.\d+\.\d+$/.test(m.version ?? "")) throw new Error(`${join(packs, name)}/extension.json is not the ${kind} pack ${name} at an x.y.z version`);
    const bytes = packArchive(join(packs, name), name);
    if (bytes.length > MAX_ARCHIVE) throw new Error(`${archivePath(kind, name)} is ${bytes.length} bytes; og apply (installPack) takes at most ${MAX_ARCHIVE}`);
    mkdirSync(join(dir, kind), { recursive: true });
    writeFileSync(join(dir, archivePath(kind, name)), bytes);
    out[name] = { url: `${base}/${archivePath(kind, name)}`, sha256: createHash("sha256").update(bytes).digest("hex"), size: bytes.length, version: m.version!, minEngine: m.minEngine ?? null };
    say(`${archivePath(kind, name)}  ${bytes.length} bytes  sha256 ${out[name]!.sha256}`);
  }
  return out;
}

/**
 * A target's layout carries no downloadable pack: no `<kind>-packs` directory
 * in engine/, overlay/ or files/, no engine/extensions/<pack> of a
 * downloadable pack's name (a pack is bundled or downloadable), and no entry
 * of the engine package's `files` that reaches packages/<kind>-packs/.
 */
export function checkPacksOutside(root: string, downloadable: string[]): void {
  const found: string[] = [];
  const walk = (rel: string) => {
    for (const e of readdirSync(join(root, rel), { withFileTypes: true })) {
      const path = `${rel}/${e.name}`;
      if (e.name === "vfx-packs" || e.name === "anim-packs") found.push(path);
      else if (e.isDirectory()) walk(path);
    }
  };
  for (const top of ["engine", "overlay", "files"]) if (existsSync(join(root, top))) walk(top);
  for (const name of downloadable) if (existsSync(join(root, "engine/extensions", name))) found.push(`engine/extensions/${name} (${name} is a downloadable pack)`);
  const pkg = join(root, "engine/package.json");
  const files = existsSync(pkg) ? ((JSON.parse(readFileSync(pkg, "utf8")) as { files?: string[] }).files ?? []) : [];
  for (const f of files) if (f.includes("vfx-packs") || f.includes("anim-packs") || f.split("/").includes("..")) found.push(`engine/package.json files: ${f}`);
  if (found.length) throw new Error(`${basename(root)} carries downloadable packs (they ship as <kind>/<name>.tar.gz only): ${found.join(", ")}`);
}

/** Installs the pinned files under `dir` (its og-assets.json; scripts/assets.ts), so a pack reads every file. */
function ensurePins(dir: string): string {
  const r = spawnSync("bun", [join(ROOT, "scripts/assets.ts"), "ensure", dir], { cwd: ROOT, stdio: ["ignore", "ignore", "inherit"] });
  if (r.status !== 0) die(`the pinned files in ${dir} are not all available`);
  return dir;
}

/** Pack sources at the packed commit, never the assembling orb's working tree. */
function packSource(revision: string, work: string, kind: PackKind): string {
  const path = `packages/${kind}-packs`;
  const to = join(work, `${kind}-packs-src`);
  const packs = join(to, path);
  mkdirSync(to, { recursive: true });
  try {
    git("cat-file", "-e", `${revision}^{commit}`);
  } catch {
    die(`the commit ${revision} is not in this clone: git fetch it, so its ${path}/ can be archived`);
  }
  if (!git("ls-tree", "-d", "--name-only", revision, path)) return packs;
  const tar = spawnSync("sh", ["-c", 'git archive "$1" "$3" | tar -xf - -C "$2"', "sh", revision, to, path], { cwd: ROOT, stdio: ["ignore", "ignore", "inherit"] });
  if (tar.status !== 0) die(`git archive ${revision} ${path} failed`);
  if (kind === "anim") for (const name of packNames(packs)) prepareAnimations(join(packs, name));
  // A revision whose packs are pinned archives only their og-assets.json; one from before keeps its files in Git.
  return existsSync(join(packs, "og-assets.json")) ? ensurePins(packs) : packs;
}

/** Assembles one target's layout under `work` and packs it into `<dir>/<archive>`. */
async function assemble(o: { dir: string; work: string; version: string; revision: string; t: Target; common: string; platformTgz: string; tsrsTgz: string | null; dawnTgz: string | null; downloadable: string[] }): Promise<Layout> {
  const { platform, tsrs, dawn, exe } = TARGETS[o.t];
  const name = `origin-engine-${o.version}-${o.t}`;
  const root = join(o.work, name);
  rmSync(root, { recursive: true, force: true });
  mkdirSync(join(root, "bin"), { recursive: true });
  copyTree(join(o.common, "engine"), join(root, "engine"));
  copyTree(join(o.common, "create"), join(root, "create"));
  copyTree(join(o.common, "overlay"), join(root, "overlay"));
  copyTree(join(o.common, "files"), join(root, "files"));

  const plat = join(o.work, `platform-${platform}`);
  unpackTgz(o.platformTgz, plat);
  mkdirSync(join(root, "engine/native"), { recursive: true });
  copyFileSync(join(plat, "origin-engine.node"), join(root, "engine/native", `origin-engine.${platform}.node`));
  if (!existsSync(join(plat, exe))) die(`${basename(o.platformTgz)} has no ${exe}`);
  copyFileSync(join(plat, exe), join(root, "bin", exe));
  chmodSync(join(root, "bin", exe), 0o755);
  rmSync(plat, { recursive: true, force: true });

  if (tsrs && o.tsrsTgz) unpackTgz(o.tsrsTgz, join(root, "node_modules/@tsrs", tsrs));

  if (o.dawnTgz) {
    const all = join(o.work, "webgpu");
    unpackTgz(o.dawnTgz, all);
    for (const part of ["package.json", "index.js", "LICENSE.md", `dist/${dawn}`]) cpSync(join(all, part), join(root, "engine/vendor/webgpu", platform, part), { recursive: true });
    rmSync(all, { recursive: true, force: true });
  }

  const build: Layout = {
    package: "@origingame/engine",
    version: o.version,
    revision: o.revision,
    target: platform,
    triple: o.t,
    og: sha256(join(root, "bin", exe)),
    addon: sha256(join(root, "engine/native", `origin-engine.${platform}.node`)),
    wasm: sha256(join(root, "engine/dist/web/origin-engine_bg.wasm")),
    wasmPublish: sha256(join(root, "engine/dist/web-publish/origin-engine_bg.wasm")),
    wasmLanes: sha256(join(root, "engine/dist/web-publish/origin-engine-lanes_bg.wasm")),
  };
  const overlayManifest = JSON.parse(readFileSync(join(root, "overlay/origin-engine.json"), "utf8")) as Record<string, unknown>;
  writeFileSync(join(root, "origin-engine.json"), `${JSON.stringify({ ...overlayManifest, build }, null, 2)}\n`);
  checkLayout(root, o.t);
  checkPacksOutside(root, o.downloadable);
  say(`${o.t}: shared asset hardlinks avoid ${deduplicateAssets(root)} repeated bytes`);

  // One portable archive: ustar/pax entries owned by root, no macOS metadata (bsdtar) or xattrs.
  const archive = join(o.dir, archiveName(o.version, o.t));
  const bsd = execFileSync("tar", ["--version"], { encoding: "utf8" }).includes("bsdtar");
  const flags = bsd ? ["--no-mac-metadata", "--no-xattrs", "--uid", "0", "--gid", "0", "--uname", "root", "--gname", "root"] : ["--owner=0", "--group=0", "--numeric-owner", "--no-xattrs"];
  rmSync(archive, { force: true });
  const r = spawnSync("tar", [...flags, "-czf", archive, "-C", o.work, name], { stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, COPYFILE_DISABLE: "1" } });
  if (r.status !== 0) die(`tar of ${name} failed`);
  rmSync(root, { recursive: true, force: true });
  say(`${basename(archive)}  ${statSync(archive).size} bytes  sha256 ${sha256(archive)}`);
  return build;
}

interface LookFile {
  url: string;
  sha256: string;
  size: number;
}
/** manifest.json's `looks`: the catalogue, and each style's preview with the version that drew it. */
export interface Looks {
  catalogue: LookFile;
  previews: Record<string, LookFile & { engine: string }>;
}
/** What render.ts --record writes for `scripts/release.sh previews`. */
interface RenderRecord {
  engine: string;
  revision: string;
  dirty: boolean;
  tier: string | null;
  og: string;
  addon: string | null;
  previews: Record<string, { sha256: string; size: number }>;
}
/** The tier the previews are drawn on: the GPU host's, which records the reference frames. */
const PREVIEW_TIER = "vulkan";
export const RENDER_RECORD = "looks-render.json";

/** One preview a version publishes: create-game's PreviewSlot (bin/creation.ts), or a catalogue look's before it. */
export interface Slot {
  path: string;
  kind: "default" | "look" | "variant";
  look?: string;
  variant?: string;
}
/** What a version publishes of its looks: manifest.json's `looks` and `creation`, and every file they bring, for SHA256SUMS. */
export interface LooksRelease {
  looks: Looks;
  creation: LookFile | null;
  files: string[];
}
/** The files below `root`, relative to it with `/`, sorted. */
function filesUnder(root: string, rel = ""): string[] {
  if (!existsSync(join(root, rel))) return [];
  return readdirSync(join(root, rel), { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? filesUnder(root, `${rel}${e.name}/`) : [`${rel}${e.name}`])).sort();
}

/**
 * Writes `<dir>/looks/catalogue.json` (the engine package's catalogue's
 * bytes) and returns manifest.json's `looks` over it and the previews in
 * `<dir>/previews/`, one per slot (a look's under its slug, a variant's under
 * `<slug>.<variant>`; ui previews are named by creation.json only),
 * after checking them against `<dir>/looks-render.json`: drawn by this
 * version at this revision from a clean templates/looks/, on the recording
 * tier, with the og and addon `linux` names (the linux-x64 archive's sha256),
 * every slot's file the one recorded and no file for no slot. Throws on any
 * difference. `filled` is what creationDocument takes.
 */
export function writeLooks(dir: string, version: string, revision: string, engine: string, linux: { og: string; addon: string }, slots: Slot[]): { looks: Looks; filled: Record<string, LookFile & { engine: string }> } {
  const file = join(dir, RENDER_RECORD);
  const where = "scripts/release.sh previews on the GPU host";
  if (!existsSync(file)) throw new Error(`no ${RENDER_RECORD} in ${dir}: the previews are drawn by ${where}`);
  const r = JSON.parse(readFileSync(file, "utf8")) as RenderRecord;
  const wrong: string[] = [];
  if (r.engine !== version) wrong.push(`drawn by engine ${r.engine}, not ${version}`);
  if (r.revision !== revision) wrong.push(`drawn at ${r.revision}, not ${revision}`);
  if (r.dirty) wrong.push("drawn from a dirty templates/looks/");
  if (r.tier !== PREVIEW_TIER) wrong.push(`drawn on ${r.tier ?? "no renderer"}, not ${PREVIEW_TIER} (the GPU host)`);
  if (r.og !== linux.og || r.addon !== linux.addon) wrong.push("drawn with another og or addon than the linux-x64 archive's");
  const paths = new Set(slots.map((s) => s.path));
  const extra = filesUnder(join(dir, "previews")).map((f) => `previews/${f}`).filter((f) => !paths.has(f));
  if (extra.length) wrong.push(`${extra.join(", ")}: no preview slot names them`);
  const previews: Looks["previews"] = {};
  const filled: Record<string, LookFile & { engine: string }> = {};
  for (const slot of slots) {
    const at = join(dir, slot.path);
    if (!/^previews\/(?:ui\/)?[a-z0-9-]+(?:\.[a-z0-9-]+)?\.webp$/.test(slot.path)) {
      wrong.push(`${slot.path} is not a preview path the downloads serve`);
      continue;
    }
    if (!existsSync(at)) {
      wrong.push(`no ${slot.path}`);
      continue;
    }
    const digest = sha256(at);
    if (r.previews[slot.path]?.sha256 !== digest) wrong.push(`${slot.path} is not the preview ${RENDER_RECORD} recorded`);
    filled[slot.path] = { url: `${DOWNLOADS}/${version}/${slot.path}`, sha256: digest, size: statSync(at).size, engine: r.engine };
    if (slot.kind === "look" || slot.kind === "variant") previews[slot.variant ? `${slot.look}.${slot.variant}` : slot.look!] = filled[slot.path]!;
  }
  if (wrong.length) throw new Error(`the previews in ${dir} are not this version's (draw them again: ${where}):\n  ${wrong.join("\n  ")}`);
  mkdirSync(join(dir, "looks"), { recursive: true });
  copyFileSync(join(engine, "knowledge/looks/catalogue.json"), join(dir, "looks/catalogue.json"));
  const at = join(dir, "looks/catalogue.json");
  return { looks: { catalogue: { url: `${DOWNLOADS}/${version}/looks/catalogue.json`, sha256: sha256(at), size: statSync(at).size }, previews }, filled };
}

/** Writes `<dir>/creation.json`, the creation document as create-game wrote it, and returns manifest.json's `creation`. */
export function writeCreation(dir: string, version: string, doc: unknown): LookFile {
  const at = join(dir, "creation.json");
  writeFileSync(at, `${JSON.stringify(doc, null, 2)}\n`);
  return { url: `${DOWNLOADS}/${version}/creation.json`, sha256: sha256(at), size: statSync(at).size };
}

/** A version's looks files, as SHA256SUMS lists them. */
const LOOK_FILE = /^(?:looks\/catalogue\.json|previews\/.+\.webp|creation\.json)$/;

/**
 * The preview slots of a packed create-game (`create/bin/create.ts`'s
 * previewSlots over its own catalogue) and its creationDocument; a
 * create-game from before them has a slot per catalogue look and no document.
 */
export async function creationOf(create: string, engine: string): Promise<{ slots: Slot[]; document: ((previews: Record<string, LookFile & { engine: string }>, catalogue: string) => unknown) | null }> {
  const mod = (await import(join(create, "bin/create.ts"))) as { previewSlots?: (catalogue: string) => Slot[]; creationDocument?: (p: object, catalogue: string) => unknown };
  if (mod.previewSlots && mod.creationDocument) return { slots: mod.previewSlots(join(engine, "knowledge/looks/catalogue.json")), document: mod.creationDocument };
  const styles = (JSON.parse(readFileSync(join(engine, "knowledge/looks/catalogue.json"), "utf8")) as { styles: { slug: string }[] }).styles;
  return { slots: styles.map((s) => ({ path: `previews/${s.slug}.webp`, kind: "look", look: s.slug })), document: null };
}

/** Signs SHA256SUMS with the release key (minisign), when OG_ENGINE_MINISIGN_KEY is set; checks the signature. */
function sign(dir: string, version: string, revision: string): boolean {
  const secret = process.env.OG_ENGINE_MINISIGN_KEY?.trim();
  if (!secret) {
    rmSync(join(dir, "SHA256SUMS.minisig"), { force: true });
    say("no OG_ENGINE_MINISIGN_KEY: SHA256SUMS is unsigned (publish refuses it)");
    return false;
  }
  const tmp = mkdtempSync(join(tmpdir(), "og-sign-"));
  try {
    const key = join(tmp, "key");
    writeFileSync(key, `${secret}\n`, { mode: 0o600 });
    const r = spawnSync("minisign", ["-S", "-s", key, "-m", join(dir, "SHA256SUMS"), "-x", join(dir, "SHA256SUMS.minisig"), "-t", `origin-engine ${version} ${revision}`], { input: "", encoding: "utf8" });
    if (r.error) die(`minisign did not start (${r.error.message}): brew install minisign, or apt-get install minisign`);
    if (r.status !== 0) die(`minisign -S failed (OG_ENGINE_MINISIGN_KEY must be an unencrypted key): ${r.stderr.trim()}`);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  const pub = process.env.OG_ENGINE_MINISIGN_PUBKEY ?? ENGINE_PUBKEY;
  if (!pub) {
    die("cannot verify SHA256SUMS.minisig: OG_ENGINE_MINISIGN_PUBKEY is empty");
  }
  const v = spawnSync("minisign", ["-V", "-q", "-P", pub, "-m", join(dir, "SHA256SUMS"), "-x", join(dir, "SHA256SUMS.minisig")], { encoding: "utf8" });
  if (v.status !== 0) die(`SHA256SUMS.minisig does not verify with the public key ${pub}: ${v.stderr.trim()}`);
  say(`signed SHA256SUMS; verified with ${pub}`);
  return true;
}

/**
 * What the platform's upload takes beside the archives:
 * manifest.json, this version's launcher installers and signed SHA256SUMS.
 * The exact `revision` identifies the source; `looks`
 * (null for a backfill) names the catalogue, previews and creation document. Returns
 * the archives' targets.
 */
export function finish(dir: string, version: string, revision: string, releasedAt: string, packs: PackSections, looks: LooksRelease | null, wasm: WasmManifest | null = null): { archives: Target[]; signed: boolean } {
  if (!VERSION_RE.test(version) || !/^[0-9a-f]{40}$/.test(revision)) die("manifest requires x.y.z and a full commit id");
  const archives = (Object.keys(TARGETS) as Target[]).filter((t) => existsSync(join(dir, archiveName(version, t))));
  const manifest = {
    version,
    releasedAt,
    revision,
    checksums: "SHA256SUMS",
    signature: "SHA256SUMS.minisig",
    targets: Object.fromEntries(
      archives.map((t) => {
        const f = join(dir, archiveName(version, t));
        return [t, { url: `${DOWNLOADS}/${version}/${archiveName(version, t)}`, sha256: sha256(f), size: statSync(f).size }];
      }),
    ),
    ...packs,
    ...(wasm ? { wasm } : {}),
    ...(looks ? { looks: looks.looks } : {}),
    ...(looks?.creation ? { creation: looks.creation } : {}),
  };
  writeFileSync(join(dir, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  const packFiles = (["vfx", "anim"] as const).flatMap(kind => Object.keys(packs[kind]).map(name => archivePath(kind, name)));
  const files = [...archives.map((t) => archiveName(version, t)), ...packFiles, ...wasmFiles(dir), ...(looks?.files ?? []), "manifest.json"];
  const { sh, ps1 } = installers();
  writeFileSync(join(dir, "install.sh"), sh, { mode: 0o755 });
  writeFileSync(join(dir, "install.ps1"), ps1);
  files.push("install.sh", "install.ps1");
  writeFileSync(join(dir, "SHA256SUMS"), files.map((f) => `${sha256(join(dir, f))}  ${f}\n`).join(""));
  for (const t of archives) {
    const size = statSync(join(dir, archiveName(version, t))).size;
    if (size > UPLOAD_LIMIT) die(`${archiveName(version, t)} is ${size} bytes; the platform's upload takes at most ${UPLOAD_LIMIT}`);
  }
  return { archives, signed: sign(dir, version, revision) };
}

/**
 * Modular WASM core + async capability sidecars (RFC-01 §3.4.5, §6):
 * copies `og-core.<hash12>.wasm`, optional `og-core-lanes.<hash12>.wasm`, and
 * every `og-cap-<name>.<hash12>.wasm` under `<dir>/wasm/`, updates
 * `dist/web-publish/capabilities/capabilities.json` with the CDN base URL, and
 * returns the `"wasm"` section for `manifest.json` v2 plus relative file paths
 * for `SHA256SUMS`.
 */
export function writeWasmCapabilities(engine: string, dir: string, version: string): { wasm: WasmManifest | null; files: string[] } {
  rmSync(join(dir, "wasm"), { recursive: true, force: true });
  const files: string[] = [];
  const publishDir = join(engine, "dist", "web-publish");
  const coreSrc = existsSync(join(publishDir, "og-core.wasm"))
    ? join(publishDir, "og-core.wasm")
    : join(publishDir, "origin-engine_bg.wasm");
  if (!existsSync(coreSrc)) return { wasm: null, files: [] };

  mkdirSync(join(dir, "wasm"), { recursive: true });
  const copyHashed = (src: string, stem: string): { filename: string; rel: string; digest: string; bytes: number } => {
    const digest = sha256(src);
    const filename = `${stem}.${digest.slice(0, 12)}.wasm`;
    const rel = `wasm/${filename}`;
    copyFileSync(src, join(dir, rel));
    files.push(rel);
    return { filename, rel, digest, bytes: statSync(src).size };
  };

  const core = copyHashed(coreSrc, "og-core");
  const lanesSrc = existsSync(join(publishDir, "og-core-lanes.wasm"))
    ? join(publishDir, "og-core-lanes.wasm")
    : join(publishDir, "origin-engine-lanes_bg.wasm");
  const lanes = existsSync(lanesSrc) ? copyHashed(lanesSrc, "og-core-lanes") : null;

  const capabilities: Partial<Record<CapabilityName, string>> = {};
  const capListing: Record<string, { file: string; bytes: number; sha256: string; base: string }> = {};
  const base = `${DOWNLOADS}/${version}/wasm/`;
  for (const cap of CAPABILITY_NAMES) {
    const candidates =
      cap === "av1"
        ? [join(publishDir, "capabilities", "og-cap-av1.wasm"), join(engine, "dist", "av1", "og-cap-av1.wasm")]
        : [join(publishDir, "capabilities", `og-cap-${cap}.wasm`)];
    const found = candidates.find((p) => existsSync(p));
    if (!found) continue;
    const copied = copyHashed(found, `og-cap-${cap}`);
    capabilities[cap] = copied.filename;
    capListing[cap] = { file: copied.filename, bytes: copied.bytes, sha256: copied.digest, base };
  }
  if (Object.keys(capListing).length > 0) {
    mkdirSync(join(publishDir, "capabilities"), { recursive: true });
    writeFileSync(join(publishDir, "capabilities", "capabilities.json"), `${JSON.stringify(capListing, null, 2)}\n`);
  }

  return {
    wasm: { core: core.filename, lanesCore: lanes?.filename ?? null, capabilities },
    files: files.sort(),
  };
}

/** The `wasm/*.wasm` files of a version's directory, sorted. */
function wasmFiles(dir: string): string[] {
  const root = join(dir, "wasm");
  if (!existsSync(root)) return [];
  return readdirSync(root, { withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith(".wasm"))
    .map((e) => `wasm/${e.name}`)
    .sort();
}

/** The platform ingress's request body limit (210 MiB). */
const UPLOAD_LIMIT = 210 * 1024 * 1024;

/** `--sign`: manifest.json, the installers and SHA256SUMS again over the archives in place, signed; release.json keeps its passes. */
function signAgain(dir: string, version: string) {
  const recordFile = join(dir, "release.json");
  if (!existsSync(recordFile)) die(`no ${recordFile}: archive the version first (scripts/release.sh pack)`);
  const record = JSON.parse(readFileSync(recordFile, "utf8")) as { version: string; revision: string; releasedAt?: string; signed?: boolean };
  if (record.version !== version) die(`${recordFile} is version ${record.version}`);
  const releasedAt = record.releasedAt ?? (JSON.parse(readFileSync(join(dir, "manifest.json"), "utf8")) as { releasedAt: string }).releasedAt;
  // The archives must be the ones the install test passed: the sums of the last run name them.
  const before = new Map(readFileSync(join(dir, "SHA256SUMS"), "utf8").split("\n").filter(Boolean).map((l) => [l.split(/\s+/)[1]!, l.split(/\s+/)[0]!] as const));
  for (const t of Object.keys(TARGETS) as Target[]) {
    const f = archiveName(version, t);
    if (existsSync(join(dir, f)) && before.get(f) !== sha256(join(dir, f))) die(`${f} is not the archive SHA256SUMS named; archive again (and verify) instead`);
  }
  // The split modules in place, as the last SHA256SUMS named them.
  for (const f of wasmFiles(dir)) if (before.get(f) !== sha256(join(dir, f))) die(`${f} is not the module SHA256SUMS named; archive again (and verify) instead`);
  const prior = JSON.parse(readFileSync(join(dir, "manifest.json"), "utf8")) as Partial<PackSections> & { looks?: Looks; creation?: LookFile; wasm?: WasmManifest };
  const packs = { vfx: prior.vfx ?? {}, anim: prior.anim ?? {} };
  for (const kind of ["vfx", "anim"] as const) for (const [name, entry] of Object.entries(packs[kind])) {
    const f = archivePath(kind, name);
    if (!existsSync(join(dir, f)) || before.get(f) !== sha256(join(dir, f)) || entry.sha256 !== before.get(f)) die(`${f} is not the archive SHA256SUMS and manifest.json named; archive again (and verify) instead`);
  }
  // The catalogue, previews, and wasm manifest in place, as the last manifest named them.
  const files = [...before.keys()].filter((f) => LOOK_FILE.test(f)).sort();
  for (const f of files) if (!existsSync(join(dir, f)) || before.get(f) !== sha256(join(dir, f))) die(`${f} is not the file SHA256SUMS named; archive again (and verify) instead`);
  const looks: LooksRelease | null = prior.looks ? { looks: prior.looks, creation: prior.creation ?? null, files } : null;
  const { archives, signed } = finish(dir, version, record.revision, releasedAt, packs, looks, prior.wasm ?? null);
  writeFileSync(recordFile, `${JSON.stringify({ ...record, releasedAt, targets: archives, signed }, null, 2)}\n`);
  say(`${version}: SHA256SUMS over ${archives.length} archive(s), manifest.json, install.sh, install.ps1${signed ? "; signed" : "; unsigned"}`);
}

async function main() {
  const argv = process.argv.slice(2);
  const opt = (n: string) => {
    const i = argv.indexOf(n);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  const dirArg = argv.find((a, i) => !a.startsWith("--") && !["--version", "--revision", "--targets", "--art-tools"].includes(argv[i - 1] ?? ""));
  const version = opt("--version");
  if (!dirArg || !version) die("usage: bun scripts/release-dist.ts <dir> --version <v> [--registry] [--revision <sha>] [--targets <t,...>] | --sign");
  if (!ENGINE_PIN_RE.test(version)) die(`${version} is not an engine version (x.y.z or x.y.z+<full commit>)`);
  const dir = resolve(dirArg);
  const [base, commit] = version.split("+") as [string, string?];
  const packDir = commit ? join(dirname(dir), base) : dir;
  if (commit) {
    delete process.env.OG_ENGINE_MINISIGN_KEY;
    delete process.env.OG_ENGINE_MINISIGN_PUBKEY;
    if (basename(dir) !== version || argv.includes("--sign") || argv.includes("--registry")) die("development archives require their own version directory and local packs");
    if (opt("--revision") && opt("--revision") !== commit) die("--revision differs from development pin");
  } else if (opt("--art-tools")) die("--art-tools is for development archives");
  if (argv.includes("--sign")) return signAgain(dir, version);
  mkdirSync(dir, { recursive: true });
  // Archiving again (after the win32-x64 tarball came in, or to sign) keeps what the first run recorded.
  const recordFile = join(dir, "release.json");
  const prior = existsSync(recordFile) ? (JSON.parse(readFileSync(recordFile, "utf8")) as { version: string; revision: string; dirty: boolean; source: string; verified?: unknown }) : undefined;
  const again = prior?.version === version ? prior : undefined;
  const registry = !commit && (argv.includes("--registry") || again?.source === "registry");

  const tgz = (name: string) => join(packDir, `origingame-${name}-${base}.tgz`);
  let releasedAt = new Date().toISOString();
  if (registry) {
    const doc = await registryDoc("@origingame/engine");
    releasedAt = doc.time[version] ?? die(`@origingame/engine@${version} is not on the registry`);
    for (const name of ["engine", "create-game", ...Object.values(TARGETS).map((t) => `engine-${t.platform}`)]) await fetchTarball(`@origingame/${name}`, version, tgz(name));
  }
  let targets = (Object.keys(TARGETS) as Target[]).filter((t) => existsSync(tgz(`engine-${TARGETS[t].platform}`)));
  const only = opt("--targets");
  if (only) {
    const want = only.split(",") as Target[];
    for (const t of want) if (!(t in TARGETS)) die(`unknown target ${t} (${Object.keys(TARGETS).join(", ")})`);
    targets = targets.filter((t) => want.includes(t));
  }
  for (const n of ["engine", "create-game"]) if (!existsSync(tgz(n))) die(`no ${tgz(n)}`);
  if (!targets.length) die(`no platform tarball in ${packDir} (origingame-engine-<platform>-${base}.tgz)`);

  // The records bind ALL hosts' payloads to one full commit, including common wasm/packages.
  // Never infer a distributed build's revision or cleanliness from the coordinator checkout.
  const packed = registry || commit ? undefined : JSON.parse(readFileSync(join(packDir, recordName("linux-x64")), "utf8")) as PackRecord;
  const revision = commit ?? opt("--revision") ?? packed?.revision ?? again?.revision ?? revisionOf(version);
  if (!/^[a-f0-9]{40}$/.test(revision)) die("archive requires a full commit id");
  const records = registry ? [] : checkPacks(packDir, base, revision, targets.map((t) => TARGETS[t].platform));
  const dirty = registry ? false : records.some((r) => r.dirty);
  if (commit && dirty) die("development archives require clean packs");
  const work = mkdtempSync(join(dir, ".work-"));
  try {
    // What every target shares, unpacked once.
    const common = join(work, "common");
    mkdirSync(common, { recursive: true });
    unpackTgz(tgz("engine"), join(common, "engine"));
    const engineJson = JSON.parse(readFileSync(join(common, "engine/package.json"), "utf8")) as { version: string; optionalDependencies?: Record<string, string>; devDependencies?: Record<string, string> };
    if (engineJson.version !== base) die(`${tgz("engine")} is version ${engineJson.version}`);
    unpackTgz(tgz("create-game"), join(common, "create"));
    if (commit) pinDevelopment(common, version);
    await writeOverlay(join(common, "engine"), join(common, "overlay"));
    const distribution = JSON.parse(readFileSync(join(common, "overlay/distribution.json"), "utf8")) as { files: { path: string; sha256?: string }[] };
    for (const f of distribution.files) {
      const source = join(common, "create/template", f.path);
      if (!existsSync(source)) die(`create-game@${version} has no template/${f.path}, which the overlay's distribution.json names`);
      const digest = sha256(source);
      if (f.sha256 && digest !== f.sha256) die(`template/${f.path} is ${digest}; distribution.json pins ${f.sha256}`);
      mkdirSync(dirname(join(common, "files", f.path)), { recursive: true });
      copyFileSync(source, join(common, "files", f.path));
    }
    mkdirSync(join(common, "files"), { recursive: true });
    const packs: PackSections = { vfx: {}, anim: {} };
    for (const kind of ["vfx", "anim"] as const) {
      packs[kind] = writePackArchives(commit ? join(dir, commit) : dir, version, kind, packSource(revision, work, kind));
    }
    if (commit) writeFileSync(join(common, "engine", BUILD_PACKS), `${JSON.stringify({ version, ...packs }, null, 2)}\n`);
    // Before the archives are assembled: publish modular WASM core + capability sidecars under wasm/.
    const wasmPack = commit ? { files: [], wasm: null } : writeWasmCapabilities(join(common, "engine"), dir, version);
    if (wasmPack.files.length) say(`${wasmPack.files.length} modular wasm file(s) under wasm/`);
    const downloadable = Object.values(packs).flatMap(section => Object.keys(section));

    const dawnVersion = engineJson.devDependencies?.webgpu;
    const dawnTgz = dawnVersion ? join(dir, ".webgpu", `webgpu-${dawnVersion}.tgz`) : null;
    if (dawnTgz) await fetchTarball("webgpu", dawnVersion!, dawnTgz);
    else say(`@origingame/engine@${version} names no webgpu: the archives have no Dawn, and og test --host web takes no captures`);

    const builds: Partial<Record<Target, Layout>> = {};
    for (const t of targets) {
      const tsrs = TARGETS[t].tsrs;
      const tsrsVersion = tsrs ? engineJson.optionalDependencies?.[`@tsrs/${tsrs}`] : undefined;
      let tsrsTgz: string | null = null;
      if (tsrs && tsrsVersion) {
        tsrsTgz = join(dir, ".tsrs", `tsrs-${tsrs}-${tsrsVersion}.tgz`);
        await fetchTarball(`@tsrs/${tsrs}`, tsrsVersion, tsrsTgz);
      } else if (tsrs) say(`@origingame/engine@${version} names no @tsrs/${tsrs}: the ${t} archive has no tsrs`);
      builds[t] = await assemble({ dir, work, version, revision, t, common, platformTgz: tgz(`engine-${TARGETS[t].platform}`), tsrsTgz, dawnTgz, downloadable });
    }

    if (commit) {
      mkdirSync(join(dir, revision), { recursive: true });
      const entry = (key: string) => ({ url: `${BUILDS}/${key}`, sha256: sha256(join(dir, key)) });
      const entries = targets.map(t => {
        const key = `${revision}/${t}.tar.gz`;
        renameSync(join(dir, archiveName(version, t)), join(dir, key));
        return [t, entry(key)];
      });
      const { sh, ps1 } = installers();
      writeFileSync(join(dir, revision, "install.sh"), sh, { mode: 0o755 });
      writeFileSync(join(dir, revision, "install.ps1"), ps1);
      const artTools: Record<string, { url: string; sha256: string }> = {};
      const art = opt("--art-tools");
      if (art) {
        const tools = readdirSync(art).sort();
        if (!tools.length) die(`${art} holds no art tools`);
        const key = `${revision}/art-tools-x86_64-unknown-linux-gnu.tar.gz`;
        execFileSync("tar", ["--owner=0", "--group=0", "--numeric-owner", "-czf", join(dir, key), "-C", art, ...tools]);
        artTools["x86_64-unknown-linux-gnu"] = entry(key);
      }
      const build = { version, revision, builtAt: releasedAt };
      writeEngineDocs(join(dir, revision), join(common, "engine"), build);
      const doc = `${JSON.stringify({ ...build, targets: Object.fromEntries(entries), installer: entry(`${revision}/install.sh`), windowsInstaller: entry(`${revision}/install.ps1`), artTools, docs: entry(`${revision}/engine-docs-v1.json`) })}\n`;
      writeFileSync(join(dir, revision, "build.json"), doc);
      mkdirSync(join(dir, "main"), { recursive: true });
      writeFileSync(join(dir, "main/latest.json"), doc);
      return;
    }
    // The previews must be this version's own (writeLooks); a backfill ships none. The Mac's pack
    // archives before the GPU host drew them: archived again after, and publish refuses a build without.
    let looks: LooksRelease | null = null;
    if (!registry && !existsSync(join(dir, RENDER_RECORD))) say(`no previews yet: scripts/release.sh previews ${version} on the GPU host, then archive again (publish refuses until then)`);
    else if (!registry) {
      const linux = builds["x86_64-unknown-linux-gnu"] ?? die("the previews are checked against the linux-x64 archive's og and addon: archive it too");
      const { slots, document } = await creationOf(join(common, "create"), join(common, "engine"));
      try {
        const { looks: manifest, filled } = writeLooks(dir, version, revision, join(common, "engine"), linux, slots);
        rmSync(join(dir, "creation.json"), { force: true });
        const creation = document ? writeCreation(dir, version, document(filled, join(common, "engine/knowledge/looks/catalogue.json"))) : null;
        looks = { looks: manifest, creation, files: ["looks/catalogue.json", ...slots.map((s) => s.path).sort(), ...(creation ? ["creation.json"] : [])] };
      } catch (e) {
        die((e as Error).message);
      }
      say(`looks/catalogue.json, ${slots.length} previews drawn by ${version} on ${PREVIEW_TIER}${looks.creation ? ", creation.json" : " (this create-game has no creation document)"}`);
    }
    const { archives, signed } = finish(dir, version, revision, releasedAt, packs, looks, wasmPack.wasm);
    // The local record publish reads; the install test adds its passes (new archives clear them).
    writeFileSync(recordFile, `${JSON.stringify({ version, revision, releasedAt, dirty, source: registry ? "registry" : "build", builtAt: new Date().toISOString(), targets: archives, signed, looks: looks !== null, verified: {} }, null, 2)}\n`);
    if (dirty) say("note: the working tree is dirty; publish refuses these until a clean tree is packed");
    say(`${version}: ${archives.length} archive(s) (${archives.join(", ")}), manifest.json, SHA256SUMS${signed ? ", SHA256SUMS.minisig" : ""}`);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (import.meta.main) await main();
