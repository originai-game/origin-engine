// `og build`'s web half: the exported game, a self-contained directory any
// static host serves.
//
//   bun src/node/web-build.ts --project <dir> --entry <src/main.ts> --out <dist>
//       [--publish] [--json] [--settings <json>]
//
// `--settings` is project.ts as og read and checked it (name, id, engine,
// module roots and the `publish` block); without it the defaults apply. The profile is
// the cooked manifest's (`profile` in cooked/bundle.ogb). Writes
// into <dist>:
//
//   index.html                 the player shell (shell/page.ts): the first look, gate, error card, badge;
//                              `<meta name="og-engine" content="<version>">`
//   play.js                    the shell, bundled (minified with --publish)
//   game.js                    the engine Worker: startWorker(game), the runtime, the game
//   shell.css, install.js      the shell's CSS and (--publish) its beforeinstallprompt hook, files
//                              so index.html has no inline script or style (a strict CSP serves it)
//   audio-worklet.js           the AudioWorklet the shell loads on the first gesture
//   audio-decoder.js           the audio decoder's Worker (src/web/audio-decoder.ts), started by
//                              the engine Worker from this file, never a `blob:` URL
//   origin-engine.js, origin-engine_bg.wasm   the web host: dist/web (every member, both physics
//                              profiles), or with --publish the publish variant, dist/web-publish,
//                              the one every game ships, 2D or 3D: each capability a split module
//                              loaded on first use
//   origin-engine-lanes.js, origin-engine-lanes_bg.wasm, snippets/
//                              (--publish, isolation not "off") the lanes variant, from the
//                              same directory: wasm atomics, rayon on a pool of
//                              Workers when the page is cross-origin isolated
//   basis/                     Binomial's Basis transcoder and its licence
//   av1/                       the AV1 fallback decoder, og-av1.wasm, and its Worker, av1-worker.js
//   cooked/                    the project's cooked bundle: the first group (everything no streaming
//                              group holds, the proxies included) and each streaming group's pack,
//                              cooked/stream/<name>.ogb; a grouped output's own file is left out
//   icons/                     the project's icon, or the brand tile at 192 and 512 px
//   licences/                  the project's NOTICE and the licence texts under its and its modules'
//                              assets/ (a font pack's OFL, an import's credit), each at its path in the project
//   og-build.json              the build manifest (the Player's contract; shape in web-build.ts)
//   _headers                   COOP/COEP/CORP and caching for static hosts (Netlify/Cloudflare Pages format)
//   origingame.runtime.json    the platform's isolation declaration, when the project wants isolation
//   manifest.webmanifest, sw.js   (--publish) the PWA manifest and the offline service worker
//
// With --publish the bundles, the engine modules and the Basis and AV1
// decoders (HASHED_FILES) are written only under their content-hashed names,
// play.<hash>.js; og-build.json's `names` maps each plain name to its file.
//
// The bytes depend only on the inputs: no dates, no absolute paths, files in
// sorted order. Prints a size table (bytes and brotli -q 11 for --publish,
// brotli -q 5 otherwise, gzip -9 without the brotli CLI; SizeRow.codec says
// which), then what a player downloads (downloadsOf: each
// page's boot, the lanes and the single-threaded page, and what comes
// later); with --json one JSON line:
//   { event: "build", ok, out, publish, files: [{ path, bytes, compressed, codec }], total, downloads, probe: { build, members }, manifest }

import { ENGINE_BUILD } from "../build-identity.ts";
import { rebuildFix } from "./addon.ts";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, extname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { readProject, readStringTableIndex } from "./project.ts";
import { CAPABILITY_NAMES, type CapabilityName, type CapabilitySpec } from "../web/capabilities.ts";
import { fileURLToPath } from "node:url";
import { bundleGame, ENGINE_ROOT } from "./build.ts";
import { decodeBundleManifest, MANIFEST_FILE, type BundleManifest } from "../bundle-manifest.ts";
import { decoderSource } from "../web/audio-decoder.ts";
import { av1WorkerSource } from "../web/video.ts";
import { BRAND_DIR } from "../../shell/brand.ts";
import { DEFAULT_PUBLISH, ENGINE_VERSION, settingsOf, type GameProfile, type ProjectSettings, type PublishSettings } from "./web-build-settings.ts";
import { AFTER_BOOT, SOUND_CHUNK, TEXTURE_MIPS, VIDEO_STREAM, WORD_DICTIONARY, downloadLines, downloadsOf, preloadsOf, serviceWorkerLists, streamGroupsOf, type Downloads, type SizeRow } from "./web-build-downloads.ts";
import { ENGINE_FACTS, buildTrace, engineFacts, integrityOf, probeOf, sha256, sizesOfFiles, walk } from "./web-build-facts.ts";
import { INSTALL_SCRIPT, PLAYER_TRANSPORTS, SHELL_DIR, aspectRatio, headersFile, loadingGround, pageHtml, pngSize, shellCss } from "./web-build-shell.ts";

export { DEFAULT_PUBLISH, ENGINE_VERSION, settingsOf, type GameProfile, type ProjectSettings, type PublishSettings } from "./web-build-settings.ts";
export { downloadLines, downloadsOf, serviceWorkerLists, streamGroupsOf, type DownloadBoot, type Downloads, type DownloadSum, type SizeRow } from "./web-build-downloads.ts";
export { ENGINE_FACTS, engineFacts, factGet, factPut, factsFile, integrityOf } from "./web-build-facts.ts";
export { INSTALL_SCRIPT, PLAYER_TRANSPORTS, aspectRatio, headersFile, pageHtml, pngSize, shellCss } from "./web-build-shell.ts";

declare module "node:fs" {
  export function cpSync(from: string, to: string, options?: { recursive?: boolean; filter?: (from: string) => boolean }): void;
  export function readdirSync(path: string): string[];
  export function realpathSync(path: string): string;
}
declare module "node:os" {
  export function availableParallelism(): number;
}

declare module "node:path" {
  export function relative(from: string, to: string): string;
  export function isAbsolute(path: string): boolean;
  export const sep: string;
}

declare const Bun: {
  build(o: { entrypoints: string[]; target: string; format: string; minify?: boolean }): Promise<{ success: boolean; logs: unknown[]; outputs: Array<{ text(): Promise<string> }> }>;
  spawnSync(cmd: string[], o?: { stdin?: Uint8Array; stdout?: string; stderr?: string }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
  spawn(cmd: string[], o: { stdin: Uint8Array; stdout: "pipe"; stderr: "ignore" }): { exited: Promise<number>; stdout: ReadableStream<Uint8Array> };
  gzipSync(data: Uint8Array, o?: { level?: number }): Uint8Array;
  which(cmd: string): string | null;
  CryptoHasher: new (algorithm: string) => { update(data: Uint8Array | string): unknown; digest(encoding: "hex" | "base64"): string };
  version: string;
};

const here = dirname(fileURLToPath(import.meta.url));
/** A licence text by its file name: `LICENSE`, `OFL-notosans.txt`, `NOTICE.md`. */
const LICENCE_TEXT = /^(LICEN[CS]ES?|NOTICE|OFL|COPYING)([-_.].*)?$/;
/** The manifest's file name (the platform's Player reads it). */
export const BUILD_MANIFEST = "og-build.json";
export interface BuildFile {
  readonly path: string;
  readonly bytes: number;
  readonly sha256: string;
}

interface PublishAssets {
  readonly input: string;
  readonly manifest: string;
  readonly manifestBytes: Uint8Array;
  readonly removed_files: string[];
  readonly omitted: Array<{ id: string; file: string; bytes: number }>;
  readonly computed: Array<{ source: string; line: number; prefix: string; reason: string }>;
}

function publishAssets(project: string, cookedManifestBytes: Uint8Array): PublishAssets {
  const path = join(project, ".og", "publish-assets.json");
  const value: unknown = JSON.parse(readFileSync(path, "utf8"));
  const expectedInput = integrityOf(cookedManifestBytes);
  const file = (v: unknown): v is string => typeof v === "string" && v.length > 0 && !isAbsolute(v) && !v.includes("\\") && !v.split("/").some((p) => p === ".." || p === "." || p === "");
  if (!(typeof value === "object" && value !== null
    && "input" in value && value.input === expectedInput
    && "manifest" in value && file(value.manifest)
    && "removed_files" in value && Array.isArray(value.removed_files) && value.removed_files.every(file)
    && "omitted" in value && Array.isArray(value.omitted) && value.omitted.every((r: unknown) => typeof r === "object" && r !== null && "id" in r && typeof r.id === "string" && "file" in r && file(r.file) && "bytes" in r && typeof r.bytes === "number" && Number.isSafeInteger(r.bytes) && r.bytes >= 0)
    && "computed" in value && Array.isArray(value.computed) && value.computed.every((r: unknown) => typeof r === "object" && r !== null && "source" in r && typeof r.source === "string" && "line" in r && typeof r.line === "number" && Number.isSafeInteger(r.line) && r.line > 0 && "prefix" in r && typeof r.prefix === "string" && "reason" in r && typeof r.reason === "string")
  )) throw new Error(`${path}: invalid or stale publication plan; retry og build to refresh it`);
  const manifestPath = join(project, value.manifest);
  if (!existsSync(manifestPath)) throw new Error(`${path}: missing pruned manifest ${value.manifest}; retry og build to refresh it`);
  const manifestBytes = new Uint8Array(readFileSync(manifestPath));
  return { ...(value as Omit<PublishAssets, "manifestBytes">), manifestBytes };
}

/** og-build.json. */
export interface BuildManifest {
  readonly engine: { readonly name: "origin-engine"; readonly version: string; readonly pinned: string };
  readonly build: "publish" | "dev";
  /** Unreachable outputs omitted from this export, and conservative computed-load retention. */
  readonly pruning: Pick<PublishAssets, "omitted" | "computed" | "removed_files"> | null;
  /** Delivery directories and their boot reachability, separate from residency. */
  readonly delivery?: readonly { directory: string; boot: boolean; files: readonly string[] }[];
  readonly game: { readonly name: string; readonly id: string; readonly profile: GameProfile };
  readonly entry: "index.html";
  /** The engine Worker's bundle as served: `game.js`, or in a publish build `game.<hash>.js`. */
  readonly worker: string;
  /** The engine module as served (`origin-engine_bg.wasm`, content-hashed in a publish build). */
  readonly wasm: string;
  /**
   * Which engine module `wasm` is: `full`
   * (a dev build: every member, both physics profiles), or `publish`, the
   * one publish module every game ships, 2D or 3D, whose capabilities
   * (both physics simulations, the 3D world) are split modules loaded on
   * first use. The lanes variant, when there is one, is its twin with wasm
   * atomics. The game's profile is `game.profile`.
   */
  readonly variant: "full" | "publish";
  /**
   * The lanes variant: the same engine built with
   * wasm atomics, which the shell boots instead when the page is cross-origin
   * isolated. Null when the build has none (a dev build, isolation "off").
   */
  readonly lanes: { readonly glue: string; readonly wasm: string } | null;
  /**
   * A publish build's content-hashed names:
   * each file's own name to the name it is served
   * by (`"game.js": "game.3f2a9c1e04b7.js"`); empty for a dev build.
   */
  readonly names: Readonly<Record<string, string>>;
  /** Font-pack faces explicitly fetched before start, with their raw byte sizes. Absent in older builds. */
  readonly fontPreloads?: readonly BuildFile[];
  readonly probe: { readonly engineBuild: string; readonly build: string; readonly members: readonly string[] };
  readonly crossOriginIsolation: "required" | "preferred" | "off";
  /**
   * Where the package is served from:
   * upload `cooked/` to `<base>/cooked/`, every file under its own name,
   * answering CORS reads from the page's origin; `origin` is what the
   * page's Content-Security-Policy must allow (`connect-src`). Null: the
   * package is next to the page.
   */
  readonly assets: { readonly base: string; readonly origin: string } | null;
  /**
   * Where og.load.data reads catalogs from (guide loading §14): `<base>/<catalog>/…`,
   * answering CORS reads from the page's origin; `origin` is what the page's
   * Content-Security-Policy must allow (`connect-src`). Null: no content base.
   */
  readonly content: { readonly base: string; readonly origin: string } | null;
  /**
   * A split engine's modules: `referenced`, the
   * ones the game names, which the boot fetches beside the primary (the
   * rest load on their first call); `base`, where they are served (the
   * engine version's `wasm/<variant>/` on the CDN, or `modules/` in this
   * output), and `origin`, what the page's Content-Security-Policy must allow
   * (`connect-src`), null when they are beside the page. Null: an unsplit engine.
   */
  readonly modules: { readonly referenced: readonly string[]; readonly base: string; readonly origin: string | null; readonly local: boolean } | null;
  readonly display: {
    readonly fit: "letterbox" | "fill";
    readonly aspect: string | null;
    readonly orientation: "any" | "landscape" | "portrait";
    readonly dprCap: number;
    readonly fullscreen: "gesture" | "off";
    readonly gate: "tap" | "none";
    readonly madeWith: boolean;
  };
  readonly icons: ReadonlyArray<{ readonly src: string; readonly sizes: string; readonly type: "image/png"; readonly source: "project" | "brand" }>;
  readonly pwa: { readonly manifest: string; readonly serviceWorker: string } | null;
  /**
   * The build's source maps: `build`, the
   * id the shell's crash reports carry (`build`), and each bundle's map. A
   * dev build serves them beside the bundles; a publish build writes them
   * under `sourcemaps/` for the platform to store privately: they are not in
   * `files` or `version`, nor precached, and a host must not serve them.
   */
  readonly sourcemaps: { readonly build: string; readonly served: boolean; readonly maps: ReadonlyArray<{ readonly bundle: string; readonly file: string; readonly map: string; readonly sha256: string }> };
  /** The Player protocol the shell speaks and over which transports. */
  readonly player: { readonly protocol: 2; readonly transports: readonly ("frame" | "page")[] };
  /** sha256 over the files' paths and hashes: the build's identity (the service worker's cache name). */
  readonly version: string;
  readonly files: readonly BuildFile[];
  readonly total: { readonly files: number; readonly bytes: number };
  /**
   * The bundle split by streaming group: the first group is what the boot
   * fetches and the service worker precaches; each other group is one pack
   * the engine fetches when the group loads (and the service worker caches
   * then). Null for a bundle without streaming groups.
   */
  readonly stream: {
    readonly first: { readonly files: number; readonly bytes: number };
    readonly groups: ReadonlyArray<StreamGroupFile>;
  } | null;
}

/** One streaming group's pack in og-build.json. */
export interface StreamGroupFile {
  readonly name: string;
  /** Its pack, a path of `files`. */
  readonly file: string;
  readonly bytes: number;
  readonly sha256: string;
  readonly priority: number;
  /** What its assets take once loaded. */
  readonly memory: number;
  readonly assets: readonly string[];
}

export interface WebBuild {
  readonly ok: boolean;
  readonly out: string;
  readonly publish: boolean;
  readonly probe: { build: string; members: string[] } | null;
  readonly manifest?: BuildManifest;
  readonly reason?: string;
}

async function bundleScript(entry: string, minify: boolean): Promise<string | { error: string }> {
  const r = await Bun.build({ entrypoints: [entry], target: "browser", format: "esm", minify });
  if (!r.success) return { error: r.logs.map(String).join("\n") };
  return r.outputs[0]!.text();
}

/**
 * Where a build's source maps go: a dev
 * build serves them beside their bundles (`game.js.map`, linked, so the
 * browser's devtools and the crash card map stacks); a publish build writes
 * them under `sourcemaps/`, unlinked, which the build's `_headers` refuse
 * and its service worker never caches: the platform takes them out of the
 * directory and stores them privately beside the release.
 */
export const SOURCEMAP_DIR = "sourcemaps";
function mapOptions(out: string, file: string, publish: boolean): { root?: string; link: boolean; file: string } {
  return publish ? { link: false, file: join(out, SOURCEMAP_DIR, `${file}.map`) } : { link: true, file: join(out, `${file}.map`) };
}

/**
 * The lanes variant's files beside the publish module (dist/web-publish;
 * scripts/build.sh);
 * snippets/ holds wasm-bindgen-rayon's Worker module.
 */
const LANES_FILES = ["origin-engine-lanes.js", "origin-engine-lanes_bg.wasm", "snippets"] as const;
/**
 * The files a publish build names by content:
 * every file the page or the engine Worker builds a
 * URL for by name, served as `<stem>.<12 hex of its sha256>.<ext>` and
 * cached for a year (`_headers`), so a new build changes the URLs of what
 * changed only. The page and the Worker find them through the page
 * configuration's `files`. Kept as they are: the entry points (index.html,
 * sw.js, og-build.json, manifest.webmanifest), the icons the manifest
 * names, `snippets/` (the lanes pool's helper, given the glue's URL) and
 * `cooked/` (named by the cook's manifest; the service worker carries an
 * unchanged one over by its sha256).
 */
export const HASHED_FILES = [
  "play.js",
  "shell.css",
  "install.js",
  "game.js",
  "audio-worklet.js",
  "audio-decoder.js",
  "origin-engine.js",
  "origin-engine_bg.wasm",
  "origin-engine-lanes.js",
  "origin-engine-lanes_bg.wasm",
  "basis/basis_transcoder.js",
  "basis/basis_transcoder.wasm",
  "av1/og-cap-av1.wasm",
  "av1/av1-worker.js",
] as const;
/** `game.js` named by its content, `game.<first 12 hex of sha256>.js`. */
export function hashedName(path: string, sha256hex: string): string {
  return path.replace(/(\.[^./]+)?$/, (ext) => `.${sha256hex.slice(0, 12)}${ext}`);
}

/**
 * Why `out` may not be wiped for a build, or null. A build replaces its
 * output directory whole, so it refuses the project itself, any ancestor of
 * it, a directory holding a project.ts, and any non-empty directory that a
 * previous build did not write (no og-build.json in it).
 */
function outRefusal(project: string, out: string): string | null {
  const real = (path: string) => (existsSync(path) ? realpathSync(path) : resolve(path));
  const root = real(project);
  const target = real(out);
  const up = relative(target, root);
  if (up === "" || !(up === ".." || up.startsWith(`..${sep}`) || isAbsolute(up))) return `${out} is the project or contains it; give an output directory inside or beside the project (default dist)`;
  if (!existsSync(target)) return null;
  if (!statSync(target).isDirectory()) return `${out} is a file, not a directory`;
  if (existsSync(join(target, "og-project.json"))) return `${out} holds an og-project.json; give an output directory of its own (default dist)`;
  if (readdirSync(target).length > 0 && !existsSync(join(target, BUILD_MANIFEST))) return `${out} is not empty and holds no ${BUILD_MANIFEST} from an earlier build, so og build will not replace it; empty or remove it, or give another output directory`;
  return null;
}

/**
 * Why a host does not belong to this package's sources, or null: the page
 * refuses to start such an export. A wasm module holds its build identity
 * as text (og_runtime_probe_get_engine_build answers it).
 */
function staleHost(engineDir: string, publish: boolean, isolated: boolean): string | null {
  const og = process.env.OG_ENGINE_BUILD;
  if (og !== undefined && og !== ENGINE_BUILD) return `this og was built from other engine sources than its engine package: the package expects build ${ENGINE_BUILD}, og reports ${og}. Fix: ${rebuildFix("native")}`;
  for (const f of ["origin-engine_bg.wasm", ...(publish && isolated ? ["origin-engine-lanes_bg.wasm"] : [])]) {
    const file = join(engineDir, f);
    if (existsSync(file) && !readFileSync(file, "latin1").includes(ENGINE_BUILD))
      return `${file} was built from other engine sources than this og, so the page would refuse to start: it does not hold build ${ENGINE_BUILD}. Fix: ${rebuildFix(publish ? "web-publish" : "web")}`;
  }
  return null;
}

/**
 * `live`: a development build whose game code `og dev --web` replaces while it runs (build.ts
 * `web-live`: the engine modules the game imports are kept for its `web-code` bundles).
 */
export async function webBuild(project: string, entry: string, out: string, publish: boolean, given?: ProjectSettings, live = false): Promise<WebBuild> {
  // Once the output directory is replaced, a failure removes what was half written,
  // so the next build is not refused for a directory without og-build.json.
  let replaced = false;
  const fail = (reason: string): WebBuild => {
    if (replaced) rmSync(out, { recursive: true, force: true });
    return { ok: false, out, publish, probe: null, reason };
  };
  const refusal = outRefusal(project, out);
  if (refusal) return fail(refusal);
  const settings = given ?? settingsOf(project);
  const p = settings.publish;
  const cooked = join(project, "cooked");
  const cookedManifestPath = join(cooked, MANIFEST_FILE);
  if (!existsSync(cookedManifestPath)) return fail(`${cooked} has no cooked bundle; retry og build to prepare it automatically`);
  const cookedManifestBytes = new Uint8Array(readFileSync(cookedManifestPath));
  let cookedManifest: BundleManifest;
  try {
    cookedManifest = decodeBundleManifest(cookedManifestBytes);
  } catch (error) {
    return fail(`${cookedManifestPath}: ${error instanceof Error ? error.message : String(error)}; retry og build to refresh it`);
  }
  const deliveryPath = join(project, ".og/cook/delivery.json");
  const delivery: Array<{ directory: string; boot: boolean; files: string[] }> = existsSync(deliveryPath)
    ? JSON.parse(readFileSync(deliveryPath, "utf8")) : [];
  const deliveryManifests = delivery.map((pack) => ({ ...pack, manifest: decodeBundleManifest(new Uint8Array(readFileSync(join(cooked, pack.directory, MANIFEST_FILE)))) }));
  // The game's profile: the cook's, from project.ts's creation form (og-bundle's look::project_profile).
  const profile: GameProfile = cookedManifest.profile;
  let assets: PublishAssets | null = null;
  {
    try {
      assets = publishAssets(project, cookedManifestBytes);
    } catch (error) {
      return fail(`cannot read publication plan: ${String(error)}; retry og build to refresh it`);
    }
    for (const load of assets.computed) process.stderr.write(`og build: ${load.source}:${load.line}: ${load.reason}; retaining ${load.prefix ? `assets under ${load.prefix}` : "all assets"}\n`);
  }
  // The engine module: a dev build takes the full one; a publish build the
  // publish module, whatever the game's profile, and its lanes variant from
  // the same directory. A 2D game's page never downloads rapier3d nor the
  // 3D world, nor a 3D game's rapier2d: each is a split module it loads
  // only once it uses it.
  const variant: BuildManifest["variant"] = publish ? "publish" : "full";
  const engineDir = join(ENGINE_ROOT, "dist", publish ? "web-publish" : "web");
  for (const f of ["origin-engine.js", "origin-engine_bg.wasm"]) {
    if (!existsSync(join(engineDir, f))) return fail(`${join(engineDir, f)} is missing: a source checkout builds the web host itself: \`scripts/install-tools.sh --web\` once (wasm-bindgen), then \`bun run build\` in packages/engine`);
  }
  const stale = staleHost(engineDir, publish, p.isolation !== "off");
  if (stale) return fail(stale);
  const vendor = join(ENGINE_ROOT, "vendor", "basis");
  if (!existsSync(join(vendor, "basis_transcoder.wasm"))) return fail(`${vendor} is missing the Basis transcoder`);
  let projectIcon: { bytes: Uint8Array; size: number } | null = null;
  if (p.icon) {
    const file = resolve(project, p.icon);
    if (!existsSync(file)) return fail(`project.ts publish.icon: ${p.icon} does not exist; give a square PNG of at least 192 px, or remove the property for the brand tile`);
    const bytes = new Uint8Array(readFileSync(file));
    const size = pngSize(bytes);
    if (!size) return fail(`project.ts publish.icon: ${p.icon} is not a PNG; give a square PNG of at least 192 px`);
    if (size.width !== size.height || size.width < 192) return fail(`project.ts publish.icon: ${p.icon} is ${size.width}x${size.height}; give a square PNG of at least 192 px (512 px is best)`);
    projectIcon = { bytes, size: size.width };
  }
  // The page shows the file itself: no wasm decodes the cooked texture yet.
  const loadingFile = typeof p.loading === "object" ? p.loading?.image : undefined;
  if (loadingFile && !existsSync(join(project, loadingFile))) return fail(`project.ts publish.loading.image: ${loadingFile} does not exist; give a PNG, JPEG or WebP under assets/, or remove the property`);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  replaced = true;
  const loadingImage = loadingFile ? `loading${extname(loadingFile)}` : undefined;
  if (loadingImage) cpSync(join(project, loadingFile!), join(out, loadingImage));

  // Inspect project metadata and string-table index once per build and reuse across all bundleGame calls.
  const checkedProject = readProject(project);
  const localeTables = checkedProject ? readStringTableIndex(project) : [];
  const preloadedGame = { project: checkedProject ?? null, stringTables: localeTables };
  const preloadedScript = { project: null, stringTables: [] as const };

  // Source maps name the game's files relative to the project and the engine's as `@origingame/engine/<path>`.
  const game = await bundleGame(entry, join(out, "game.js"), live && !publish ? "web-live" : "web", publish, { root: project, ...mapOptions(out, "game.js", publish) }, undefined, preloadedGame);
  if (!game.ok) return fail(`bundling ${entry}: ${game.reason}`);
  for (const [file, src] of [["play.js", join(here, "..", "web", "play.ts")], ["audio-worklet.js", join(here, "..", "web", "audio-worklet.ts")]] as const) {
    const b = await bundleGame(src, join(out, file), "script", publish, { root: project, ...mapOptions(out, file, publish) }, undefined, preloadedScript);
    if (!b.ok) return fail(`bundling ${file}: ${b.reason}`);
  }
  const gameGraphFile = join(out, "game.js.graph.json");
  const reachedGameFiles = existsSync(gameGraphFile)
    ? ((JSON.parse(readFileSync(gameGraphFile, "utf8")) as { files?: string[] }).files ?? undefined)
    : undefined;
  // Bundle graphs contain local absolute paths and are build inputs only, never shipped.
  for (const file of ["game.js", "play.js", "audio-worklet.js"]) rmSync(join(out, `${file}.graph.json`), { force: true });
  for (const f of ["origin-engine.js", "origin-engine_bg.wasm"]) cpSync(join(engineDir, f), join(out, f));
  // The lanes variant needs cross-origin isolation, which only a build that declares it can get.
  const missingLanes = publish && p.isolation !== "off" ? LANES_FILES.filter((f) => !existsSync(join(engineDir, f))) : [];
  const lanes = publish && p.isolation !== "off" && missingLanes.length === 0;
  if (missingLanes.length > 0) {
    process.stderr.write(
      `og build: warning: ${join(engineDir, missingLanes[0]!)} is missing, so this build ships single-threaded (no lanes variant); \`bun run build\` in packages/engine builds it (scripts/build.sh)\n`,
    );
  }
  if (lanes) {
    for (const f of LANES_FILES) cpSync(join(engineDir, f), join(out, f), { recursive: true });
  }
  // Explicit async WASM capability sidecar (`og-cap-av1.wasm`):
  // served from the engine version's CDN directory, or copied locally beside the page.
  const referenced: CapabilityName[] = publish && (reachedGameFiles ?? []).some((f) => {
    try { return /\bog\.video\b|\bVideoPlayer\b/.test(readFileSync(f, "utf8")); } catch { return false; }
  }) ? ["av1"] : [];
  const capabilitiesSpec = ((): CapabilitySpec | null => {
    const capDir = join(engineDir, "capabilities");
    if (!publish || !existsSync(capDir)) return null;
    const listing = join(capDir, "capabilities.json");
    const listed = existsSync(listing)
      ? (JSON.parse(readFileSync(listing, "utf8")) as Record<string, { file: string; base?: string; sha256?: string }>)
      : {};
    const entries: Array<[CapabilityName, { file: string; base?: string; sha256?: string }]> = [];
    for (const cap of CAPABILITY_NAMES) {
      if (listed[cap]) {
        entries.push([cap, listed[cap]!]);
      } else if (existsSync(join(capDir, `og-cap-${cap}.wasm`))) {
        entries.push([cap, { file: `capabilities/og-cap-${cap}.wasm` }]);
      }
    }
    if (entries.length === 0) return null;
    const cdn = p.modules === "cdn" ? entries[0]?.[1].base : undefined;
    if (!cdn) {
      cpSync(capDir, join(out, "capabilities"), { recursive: true });
      rmSync(join(out, "capabilities", "capabilities.json"), { force: true });
    }
    const files: Partial<Record<CapabilityName, string>> = {};
    const hashes: Partial<Record<CapabilityName, string>> = {};
    for (const [cap, e] of entries) {
      files[cap] = cdn ? basename(e.file) : e.file.startsWith("capabilities/") ? e.file : `capabilities/${basename(e.file)}`;
      if (cdn) {
        if (typeof e.sha256 === "string" && e.sha256.length === 64) hashes[cap] = e.sha256;
      } else {
        const localFile = join(out, files[cap]!);
        if (existsSync(localFile)) hashes[cap] = sha256(new Uint8Array(readFileSync(localFile)));
      }
    }
    return {
      base: cdn ?? "",
      files,
      required: referenced.filter((cap) => cap in files),
      ...(Object.keys(hashes).length > 0 ? { hashes } : {}),
    };
  })();
  if (publish && p.modules === "cdn" && capabilitiesSpec && capabilitiesSpec.base === "") {
    process.stderr.write(`og build: note: this engine (${ENGINE_VERSION}) names no CDN for its capability modules (checkout build), so they are copied into ${join(out, "capabilities")}\n`);
  }
  const finalManifest = assets ? decodeBundleManifest(assets.manifestBytes) : cookedManifest;
  const usesRuntimeBundle = (reachedGameFiles ?? []).some((f) => {
    if (!f.startsWith(project + sep) || !existsSync(f)) return false;
    return /\bog\.load\.bundle\b/.test(readFileSync(f, "utf8"));
  });
  // Only ship the Basis transcoder when the build can load Basis textures
  // (or in dev builds / remote content / runtime bundles), and only ship the
  // AV1 fallback decoder when video is present or referenced.
  const allManifests = deliveryManifests.length ? deliveryManifests.map((pack) => pack.manifest) : [finalManifest];
  const needsBasis = !publish || Boolean(p.content) || usesRuntimeBundle || allManifests.some((m) => m.outputs.some((o) => o.type === "og.Texture" || o.type === "og.TextureArray" || o.type === "og.Lightmap"));
  const needsAv1 = Boolean(p.content) || usesRuntimeBundle || referenced.includes("av1") || allManifests.some((m) => m.outputs.some((o) => o.type === "og.Video" || o.type === "og.VideoStream" || o.type === "og.VideoChunk" || VIDEO_STREAM.test(o.file)));
  if (needsBasis) cpSync(vendor, join(out, "basis"), { recursive: true });
  // The AV1 fallback decoder, fetched only by a browser without AV1 in WebCodecs (src/web/video.ts).
  const av1 = join(ENGINE_ROOT, "dist", "av1", "og-cap-av1.wasm");
  const hasAv1 = needsAv1 && existsSync(av1);
  if (hasAv1) {
    cpSync(av1, join(out, "av1", "og-cap-av1.wasm"));
    writeFileSync(join(out, "av1", "av1-worker.js"), av1WorkerSource());
  }
  // The shell's CSS, its install hook and the audio decoder's Worker are files, never inline
  // or `blob:`, so a strict Content-Security-Policy serves them.
  writeFileSync(join(out, "shell.css"), shellCss(loadingGround(p)));
  if (publish) writeFileSync(join(out, "install.js"), INSTALL_SCRIPT);
  writeFileSync(join(out, "audio-decoder.js"), decoderSource());
  cpSync(cooked, join(out, "cooked"), { recursive: true });
  if (delivery.length) {
    const runtimeFiles = new Set(delivery.flatMap((p) => p.files));
    for (const path of walk(join(out, "cooked"))) {
      if (!runtimeFiles.has(relative(join(out, "cooked"), path).split("\\").join("/"))) rmSync(path);
    }
  }
  if (assets) {
    for (const file of assets.removed_files) rmSync(join(out, "cooked", file), { force: true });
    writeFileSync(join(out, "cooked", MANIFEST_FILE), assets.manifestBytes);
  }
  // Streaming groups: a grouped output is read from its group's pack, so its own file is not shipped.
  const split = streamGroupsOf(finalManifest);
  const preloads = preloadsOf(finalManifest);
  for (const f of split.grouped) rmSync(join(out, "cooked", f), { force: true });
  const packs = new Set(split.groups.map((g) => `cooked/${g.file}`));
  const streamGroups = deliveryManifests.length
    ? deliveryManifests.flatMap((pack) => streamGroupsOf(pack.manifest).groups.map((g) => ({ ...g, file: pack.directory ? `${pack.directory}/${g.file}` : g.file })))
    : split.groups;
  for (const pack of deliveryManifests) {
    const prefix = pack.directory ? `cooked/${pack.directory}/` : "cooked/";
    for (const group of streamGroupsOf(pack.manifest).groups) packs.add(`${prefix}${group.file}`);
    for (const preload of preloadsOf(pack.manifest)) preloads.add(`${prefix}${preload.slice("cooked/".length)}`);
    if (!pack.boot) for (const file of pack.files) packs.add(`cooked/${file}`);
  }

  // What the game carries of others' work goes out with its licences.
  const assetDirs = ["", ...settings.moduleRoots].map((module) => join(project, module, "assets")).filter((d) => existsSync(d));
  for (const file of [join(project, "NOTICE"), ...assetDirs.flatMap((d) => walk(d)).filter((f) => LICENCE_TEXT.test(basename(f)))]) {
    if (existsSync(file)) cpSync(file, join(out, "licences", relative(project, file)));
  }

  // Icons: the project's, or the brand tile (shell/brand, from the platform's packages/brand).
  mkdirSync(join(out, "icons"), { recursive: true });
  const icons: Array<BuildManifest["icons"][number]> = [];
  if (projectIcon) {
    writeFileSync(join(out, "icons", "icon.png"), projectIcon.bytes);
    icons.push({ src: "icons/icon.png", sizes: `${projectIcon.size}x${projectIcon.size}`, type: "image/png", source: "project" });
  } else {
    for (const n of [192, 512]) {
      cpSync(join(BRAND_DIR, `icon-${n}.png`), join(out, "icons", `icon-${n}.png`));
      icons.push({ src: `icons/icon-${n}.png`, sizes: `${n}x${n}`, type: "image/png", source: "brand" });
    }
  }
  const icon = icons[icons.length - 1]!.src;

  // Content-hashed names (a publish build): what the page and the Worker
  // fetch by name is served as `<stem>.<hash>.<ext>`, found through the
  // configuration's `files` and the platform through og-build.json.
  const names: Record<string, string> = {};
  if (publish) {
    for (const f of HASHED_FILES) {
      const from = join(out, f);
      if (!existsSync(from)) continue;
      const name = hashedName(f, sha256(new Uint8Array(readFileSync(from))));
      renameSync(from, join(out, name));
      names[f] = name;
    }
  }
  const served = (f: string) => names[f] ?? f;

  // What the boot fetches, so its progress is the bytes received: the first
  // group without the chunks of a chunked sound after its first, which the
  // engine fetches ahead of the playheads, nor streamed textures' whole
  // chains (`#mips`), which it fetches when they are big on screen (never
  // at boot).
  const wasmBytes = statSync(join(out, served("origin-engine_bg.wasm"))).size;
  const firstGroup = walk(join(out, "cooked")).filter((f) => {
    const path = relative(out, f).split("\\").join("/");
    return !packs.has(path) && !SOUND_CHUNK.test(path) && !TEXTURE_MIPS.test(path) && (!AFTER_BOOT.test(path) || preloads.has(path)) && !WORD_DICTIONARY.test(path) && !VIDEO_STREAM.test(path);
  });
  const cookedBytes = firstGroup.filter((f) => basename(f) !== MANIFEST_FILE).reduce((n, f) => n + statSync(f).size, 0);
  // The build id a crash report names: the bundles whose stacks the maps resolve.
  const bundles = ["game.js", "play.js", "audio-worklet.js"];
  const buildId = sha256(bundles.map((f) => `${f}\0${sha256(new Uint8Array(readFileSync(join(out, served(f)))))}\n`).join("")).slice(0, 16);
  const projectServer = (checkedProject?.input as { server?: { entry?: string; contract?: string; db?: string } } | undefined)?.server;
  const serverEntry = projectServer?.entry ? resolve(project, projectServer.entry) : null;
  const hasServer = Boolean(serverEntry && existsSync(serverEntry));
  const config = {
    engine: ENGINE_VERSION,
    buildId,
    telemetry: p.telemetry,
    build: publish ? "publish" : "dev",
    name: settings.name,
    ...(settings.startup ? {project: settings.startup} : {}),
    isolation: p.isolation,
    fit: p.fit,
    aspect: aspectRatio(p.aspect),
    aspectMin: aspectRatio(p.aspectMin),
    aspectMax: aspectRatio(p.aspectMax),
    orientation: p.orientation,
    dprCap: p.dprCap,
    fullscreen: p.fullscreen,
    gate: p.gate,
    madeWith: p.madeWith,
    ...(p.pipelines !== "auto" ? { pipelines: p.pipelines } : {}),
    ...(hasServer ? { server: true } : {}),
    ...(p.loading === "page" ? { pageLoading: true } : {}),
    serviceWorker: publish,
    expect: { wasm: wasmBytes, cooked: cookedBytes, lanes: lanes ? statSync(join(out, served("origin-engine-lanes_bg.wasm"))).size : 0 },
    files: names,
    // The package on its asset base: the boot fetches the manifest against
    // this integrity, and every other file against the manifest's.
    ...(p.assets ? { assets: { base: p.assets, manifest: integrityOf(new Uint8Array(readFileSync(join(out, "cooked", MANIFEST_FILE)))) } } : {}),
    ...(p.content ? { content: p.content } : {}),
    // The page resolves a capability base given as "" against itself (shell/page.ts).
    ...(capabilitiesSpec ? { capabilities: capabilitiesSpec } : {}),
    ...(needsBasis ? {} : { noBasis: true }),
    ...(hasAv1 ? {} : { noAv1: true }),
  };
  writeFileSync(join(out, "index.html"), pageHtml({ settings, profile, publish, config, icon, pwa: publish, ...(loadingImage ? { loadingImage: served(loadingImage) } : {}), play: served("play.js"), css: served("shell.css"), install: served("install.js") }));
  writeFileSync(join(out, "_headers"), headersFile(p.isolation, Object.values(names)));
  if (p.isolation !== "off") writeFileSync(join(out, "origingame.runtime.json"), JSON.stringify({ crossOriginIsolated: true }) + "\n");
  if (publish) {
    const webmanifest = {
      id: "./",
      name: settings.name,
      short_name: p.shortName ?? settings.name,
      start_url: "./",
      scope: "./",
      display: "standalone",
      orientation: p.orientation,
      background_color: loadingGround(p),
      theme_color: loadingGround(p),
      icons: icons.map((i) => ({ src: i.src, sizes: i.sizes, type: i.type, purpose: "any" })),
    };
    writeFileSync(join(out, "manifest.webmanifest"), JSON.stringify(webmanifest, null, 2) + "\n");
  }

  if (hasServer && serverEntry) {
    const serverOutDir = join(out, "server");
    mkdirSync(serverOutDir, { recursive: true });
    const built = await (Bun.build as unknown as (o: {
      entrypoints: string[];
      target: string;
      format: string;
      minify?: boolean;
      external?: string[];
    }) => Promise<{ success: boolean; logs: unknown[]; outputs: Array<{ text(): Promise<string> }> }>)({
      entrypoints: [serverEntry],
      target: "bun",
      format: "esm",
      minify: publish,
      external: ["bun:sqlite"],
    });
    if (!built.success || built.outputs.length === 0) {
      return fail(`server bundle failed: ${built.logs.map(String).join("; ")}`);
    }
    const serverCode = await built.outputs[0]!.text();
    writeFileSync(join(serverOutDir, "server.js"), serverCode);
    writeFileSync(
      join(serverOutDir, "og-server.json"),
      JSON.stringify(
        {
          engine: ENGINE_VERSION,
          engineBuild: ENGINE_BUILD,
          game: settings.id,
          entry: "server.js",
          source: projectServer?.entry ?? "server/main.ts",
          ...(projectServer?.contract ? { contract: projectServer.contract } : {}),
          ...(projectServer?.db ? { db: projectServer.db } : {}),
          sha256: sha256(serverCode),
        },
        null,
        2,
      ) + "\n",
    );
  }

  const fileRows = (): BuildFile[] =>
    walk(out)
      .filter((path) => {
        const rel = relative(out, path).split("\\").join("/");
        return !rel.startsWith("server/");
      })
      .map((path) => {
        const bytes = new Uint8Array(readFileSync(path));
        return { path: relative(out, path).split("\\").join("/"), bytes: bytes.length, sha256: sha256(bytes) };
      })
      .filter((f) => f.path !== BUILD_MANIFEST && !f.path.startsWith(`${SOURCEMAP_DIR}/`))
      .sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
  const identity = (rows: BuildFile[]) => sha256(rows.filter((f) => f.path !== "sw.js").map((f) => `${f.path}\0${f.sha256}\n`).join(""));
  let version = identity(fileRows());
  if (publish) {
    const sw = await bundleScript(join(SHELL_DIR, "sw.ts"), true);
    if (typeof sw !== "string") return fail(`bundling sw.js: ${sw.error}`);
    // The first group is precached, and the capability modules where they can be fetched; a
    // streaming group's pack, a sound's chunks, a texture's mip chain and a video's stream are
    // cached when the engine fetches them, and so is a CDN module the game does not reference.
    const rows = fileRows();
    const lists = serviceWorkerLists(rows.map((f) => f.path), packs, preloads);
    // Each file's content, so a new build's worker carries what did not change over from the old cache.
    const known = new Set([...lists.files, ...lists.single, ...lists.lanes, ...lists.optional, ...lists.lazy]);
    const hashes: Record<string, string> = Object.fromEntries(rows.filter((f) => known.has(f.path)).map((f) => [f.path, f.sha256.slice(0, 16)]));
    if (capabilitiesSpec && capabilitiesSpec.base !== "") {
      const { base, files, required, hashes: pins } = capabilitiesSpec;
      const dir = base.endsWith("/") ? base : `${base}/`;
      for (const [name, file] of Object.entries(files) as Array<[CapabilityName, string]>) {
        const url = new URL(file, dir).href;
        (required.includes(name) ? lists.optional : lists.lazy).push(url);
        const h = pins?.[name];
        if (h) hashes[url] = h.slice(0, 16);
      }
    }
    lists.lazy = [...new Set(lists.lazy)].sort();
    writeFileSync(join(out, "sw.js"), `const OG_SW=${JSON.stringify({ version: version.slice(0, 16), ...lists, hashes, ...(p.assets ? { assets: p.assets } : {}) })};\n${sw}`);
    version = identity(fileRows());
  }

  const probe = await probeOf(join(out, served("origin-engine.js")), join(out, served("origin-engine_bg.wasm")), profile);
  const rows = fileRows();
  const manifest: BuildManifest = {
    engine: { name: "origin-engine", version: ENGINE_VERSION, pinned: settings.engine },
    build: publish ? "publish" : "dev",
    delivery,
    pruning: assets ? { omitted: assets.omitted, computed: assets.computed, removed_files: assets.removed_files } : null,
    game: { name: settings.name, id: settings.id, profile },
    entry: "index.html",
    worker: served("game.js"),
    wasm: served("origin-engine_bg.wasm"),
    variant,
    lanes: lanes ? { glue: served("origin-engine-lanes.js"), wasm: served("origin-engine-lanes_bg.wasm") } : null,
    names,
    fontPreloads: rows.filter((f) => preloads.has(f.path)),
    probe: { engineBuild: ENGINE_BUILD, build: probe?.build ?? (publish ? "publish" : "release"), members: probe?.members ?? [] },
    crossOriginIsolation: p.isolation,
    assets: p.assets ? { base: p.assets, origin: new URL(p.assets).origin } : null,
    content: p.content ? { base: p.content, origin: new URL(p.content).origin } : null,
    modules: capabilitiesSpec
      ? { referenced: capabilitiesSpec.required, base: capabilitiesSpec.base || "capabilities/", origin: capabilitiesSpec.base ? new URL(capabilitiesSpec.base).origin : null, local: capabilitiesSpec.base === "" }
      : null,
    display: { fit: p.fit, aspect: p.aspect, orientation: p.orientation, dprCap: p.dprCap, fullscreen: p.fullscreen, gate: p.gate, madeWith: p.madeWith },
    icons,
    pwa: publish ? { manifest: "manifest.webmanifest", serviceWorker: "sw.js" } : null,
    sourcemaps: {
      build: buildId,
      served: !publish,
      maps: bundles.map((bundle) => {
        const map = publish ? `${SOURCEMAP_DIR}/${bundle}.map` : `${bundle}.map`;
        return { bundle, file: served(bundle), map, sha256: sha256(new Uint8Array(readFileSync(join(out, map)))) };
      }),
    },
    player: { protocol: 2, transports: PLAYER_TRANSPORTS },
    version,
    files: rows,
    total: { files: rows.length, bytes: rows.reduce((n, f) => n + f.bytes, 0) },
    stream:
      streamGroups.length === 0
        ? null
        : {
            first: { files: firstGroup.length, bytes: firstGroup.reduce((n, f) => n + statSync(f).size, 0) },
            groups: streamGroups.map((g) => {
              const row = rows.find((f) => f.path === `cooked/${g.file}`);
              return { name: g.name, file: `cooked/${g.file}`, bytes: row?.bytes ?? 0, sha256: row?.sha256 ?? "", priority: g.priority, memory: g.memory, assets: g.assets };
            }),
          },
  };
  writeFileSync(join(out, BUILD_MANIFEST), JSON.stringify(manifest, null, 2) + "\n");
  return { ok: true, out, publish, probe, manifest };
}

/** A build's size table (sizesOf): every file, their sum, and what each page downloads. */
export interface BuildSizes {
  readonly files: SizeRow[];
  readonly total: { bytes: number; compressed: number };
  /** Each explicitly prefetched font, including its compressed transfer size. */
  readonly fontPreloads?: readonly SizeRow[];
  /** What each page downloads (boot and later); `total` is every file of the directory. */
  readonly downloads: Downloads;
}

/**
 * The size table of a build in `out`: what a player can fetch, each file
 * compressed as it is served: brotli -q 11 for a publish build, -q 5
 * otherwise (brotliQuality; each row's codec says which). Source maps are
 * the developer's (and a publish build's are never served). Measured apart
 * from webBuild, which does not need it: brotli -q 11 of an engine module
 * takes a core for a minute or more, so the files are compressed at once,
 * one per core.
 */
export async function sizesOf(out: string, publish: boolean): Promise<BuildSizes> {
  const paths = walk(out).filter((path) => !path.endsWith(".map"));
  const sizes = await sizesOfFiles(paths, publish);
  const files: SizeRow[] = paths.map((path, i) => ({ path: relative(out, path), bytes: sizes[i]!.bytes, compressed: sizes[i]!.size, codec: sizes[i]!.codec }));
  const total = files.reduce((t, f) => ({ bytes: t.bytes + f.bytes, compressed: t.compressed + f.compressed }), { bytes: 0, compressed: 0 });
  const preloads = preloadsOf(decodeBundleManifest(new Uint8Array(readFileSync(join(out, "cooked", MANIFEST_FILE)))));
  // The split modules the boot puts in place (og-build.json `modules`, null for an unsplit engine).
  const manifest = join(out, BUILD_MANIFEST);
  const build = existsSync(manifest) ? JSON.parse(readFileSync(manifest, "utf8")) as Partial<BuildManifest> : null;
  const delivery = new Set(build?.delivery?.filter((p) => !p.boot).flatMap((p) => p.files.map((f) => `cooked/${f}`)) ?? []);
  for (const preload of build?.fontPreloads ?? []) preloads.add(preload.path);
  return { files, total, fontPreloads: files.filter((f) => preloads.has(f.path)), downloads: downloadsOf(files, preloads, new Set(build?.modules?.referenced ?? []), delivery) };
}

function table(b: BuildSizes): string {
  const codec = b.files[0]?.codec ?? "brotli-11";
  const rows = [["file", "bytes", codec], ...b.files.map((f) => [f.path, String(f.bytes), String(f.compressed)]), ["total (every file; not a download)", String(b.total.bytes), String(b.total.compressed)]];
  const w = [0, 1, 2].map((i) => Math.max(...rows.map((r) => r[i]!.length)));
  return rows.map((r) => `${r[0]!.padEnd(w[0]!)}  ${r[1]!.padStart(w[1]!)}  ${r[2]!.padStart(w[2]!)}`).join("\n") + "\n";
}

if (import.meta.main) {
  const argv = process.argv.slice(2);
  const opt = (name: string) => {
    const i = argv.indexOf(name);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  if (argv.includes("--engine-facts")) {
    const facts = await engineFacts();
    writeFileSync(ENGINE_FACTS, JSON.stringify(facts));
    process.stdout.write(`${ENGINE_FACTS}: ${Object.keys(facts).length} facts\n`);
    process.exit(0);
  }
  const project = opt("--project");
  const entry = opt("--entry");
  const out = opt("--out");
  if (!project || !entry || !out) {
    process.stderr.write("usage: bun src/node/web-build.ts --project <dir> --entry <src/main.ts> --out <dist> [--publish] [--json] [--settings <json>]\n");
    process.exit(2);
  }
  const given = opt("--settings");
  let settings: ProjectSettings | undefined;
  if (given) {
    const s = JSON.parse(given) as Omit<ProjectSettings, "publish"> & { publish?: Partial<PublishSettings> };
    settings = { ...s, publish: { ...DEFAULT_PUBLISH, ...s.publish } };
  }
  buildTrace("export-start");
  const b = await webBuild(resolve(project!), resolve(entry!), resolve(out!), argv.includes("--publish"), settings);
  buildTrace("export-complete", { ok: b.ok });
  if (!b.ok) {
    if (argv.includes("--json")) process.stdout.write(JSON.stringify({ event: "build", ...b, files: [], total: { bytes: 0, compressed: 0 } }) + "\n");
    process.stderr.write(`og build: ${b.reason}\n`);
    process.exit(1);
  }
  if (argv.includes("--export-only")) process.exit(0);
  const sizes = await sizesOf(b.out, b.publish);
  buildTrace("sizes-complete", { files: sizes.files.length, ...sizes.total });
  if (argv.includes("--json")) process.stdout.write(JSON.stringify({ event: "build", ok: b.ok, out: b.out, publish: b.publish, ...sizes, probe: b.probe, manifest: b.manifest }) + "\n");
  else {
    process.stdout.write(table(sizes));
    process.stdout.write(downloadLines(sizes.downloads, sizes.files[0]?.codec ?? "brotli-11"));
    for (const f of sizes.fontPreloads ?? []) process.stdout.write(`  preload font ${f.path}: ${f.bytes} bytes, ${f.compressed} B compressed\n`);
    if (b.probe) process.stdout.write(`probe: ${b.probe.build} build, ${b.probe.members.length} members: ${b.probe.members.join(", ")}\n`);
    process.stdout.write(`${BUILD_MANIFEST}: ${b.manifest!.build} build of ${b.manifest!.game.name}, engine ${b.manifest!.engine.version}, isolation ${b.manifest!.crossOriginIsolation}, version ${b.manifest!.version.slice(0, 16)}\n`);
  }
}
