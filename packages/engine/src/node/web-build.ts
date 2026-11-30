// `og build`'s web half: the exported game, a self-contained directory any
// static host serves (docs/web-export.md).
//
//   bun src/node/web-build.ts --project <dir> --entry <src/main.ts> --out <dist>
//       [--publish] [--json] [--settings <json>]
//
// `--settings` is project.ts as og read and checked it (name, id, engine
// and the `publish` block); without it the defaults apply. The profile is
// the cooked manifest's (`profile` in cooked/bundle.ogb). Writes
// into <dist>:
//
//   index.html                 the player shell (shell/page.ts): boot splash, gate, error card, badge;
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
//                              loaded on first use (docs/web-export.md §Variants, §Modules)
//   origin-engine-lanes.js, origin-engine-lanes_bg.wasm, snippets/
//                              (--publish, isolation not "off") the lanes variant, from the
//                              same directory: wasm atomics, rayon on a pool of
//                              Workers when the page is cross-origin isolated
//   basis/                     Binomial's Basis transcoder and its licence
//   av1/                       the AV1 fallback decoder, og-av1.wasm, and its Worker, av1-worker.js
//   cooked/                    the project's cooked bundle: the first group (everything no streaming
//                              group holds, the proxies included) and each streaming group's pack,
//                              cooked/stream/<name>.ogb; a grouped output's own file is left out;
//                              og.motion's model, cooked/motion/model.ogb, fetched after boot
//   icons/                     the project's icon, or the brand tile at 192 and 512 px
//   og-build.json              the build manifest (the Player's contract; shape in docs/web-export.md)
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
import { appendFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { referencedModules } from "./modules.ts";
import { readProject, type CheckedProject } from "./project.ts";
import type { EngineModules } from "../web/split.ts";
import bindingsJson from "../../types/bindings.json" with { type: "json" };
import { fileURLToPath, pathToFileURL } from "node:url";
import { availableParallelism } from "node:os";
import { bundleGame, ENGINE_ROOT } from "./build.ts";
import { decodeBundleManifest, MANIFEST_FILE, type BundleManifest } from "../bundle-manifest.ts";
import { unhashed } from "../sourcemap.ts";
import { decoderSource } from "../web/audio-decoder.ts";
import { av1WorkerSource } from "../web/video.ts";
import { bootMark, engineMark, motionSubset, shellTokens, SHELL_MOTIONS, BRAND_DIR } from "../../shell/brand.ts";

declare module "node:fs" {
  export function cpSync(from: string, to: string, options?: { recursive?: boolean }): void;
  export function readdirSync(path: string): string[];
  export function realpathSync(path: string): string;
}
declare module "node:os" {
  export function availableParallelism(): number;
}

// Opt-in evidence survives a killed exporter without changing its stdout protocol.
function buildTrace(event: string, fields: Record<string, unknown> = {}): void {
  const file = process.env.OG_BUILD_TRACE;
  if (!file) return;
  try {
    appendFileSync(file, JSON.stringify({ at: Date.now(), pid: process.pid, event, ...fields }) + "\n");
  } catch {
    // Diagnostics cannot make a build fail.
  }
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
const SHELL_DIR = join(ENGINE_ROOT, "shell");
export const ENGINE_VERSION = (JSON.parse(readFileSync(join(ENGINE_ROOT, "package.json"), "utf8")) as { version: string }).version;

/** The manifest's file name (the platform's Player reads it). */
export const BUILD_MANIFEST = "og-build.json";
/**
 * The Player transports the shell speaks: `frame` (protocol 2 over postMessage to a
 * framing Player) and `page` (protocol 2 over same-origin HTTP when the page is the
 * top-level document). Written as `<meta name="og-player">` and og-build.json `player`.
 */
export const PLAYER_TRANSPORTS = ["frame", "page"] as const;

export interface SizeRow {
  readonly path: string;
  readonly bytes: number;
  readonly compressed: number;
  /**
   * What `compressed` measures: `brotli-11` (brotli -q 11, a publish build:
   * the size gate's and the release report's codec), `brotli-5` (brotli -q 5,
   * a development build: seconds for the development engine, where -q 11
   * takes minutes; its engine module comes out about 30% larger than at
   * -q 11) or `gzip-9` (without the brotli CLI).
   */
  readonly codec: "brotli-11" | "brotli-5" | "gzip-9";
}

/** project.ts's `publish` block as og checked it (crates/og-cli/src/project.rs). */
export interface PublishSettings {
  readonly probe: "player" | "all";
  readonly isolation: "required" | "preferred" | "off";
  readonly orientation: "any" | "landscape" | "portrait";
  readonly fit: "letterbox" | "fill";
  /** `"16:9"` and the like; absent: the screen's own. */
  readonly aspect: string | null;
  /** With `fill`: the narrowest and widest aspects the canvas takes (`"16:10"`, `"21:9"`); past them, bars. Absent: unbounded. */
  readonly aspectMin: string | null;
  readonly aspectMax: string | null;
  readonly dprCap: number;
  readonly fullscreen: "gesture" | "off";
  readonly gate: "tap" | "none";
  readonly madeWith: boolean;
  /** A PNG relative to the project, square, at least 192 px. */
  readonly icon: string | null;
  /** The installed app's short name; absent: the name. */
  readonly shortName: string | null;
  /**
   * Field telemetry (docs/web-export.md §Telemetry): `on` reports a crash's
   * stack, tick and context, the boot's stages, frame-time and hitch counts
   * and load failures to the Player; `off` measures and sends none of it,
   * only the lifecycle protocol 2 needs (`start`, `ready`, `fail`, `crash`
   * with its name and fingerprint, `end`).
   */
  readonly telemetry: "on" | "off";
  /**
   * How the web page makes the renderer's frame pipelines (docs/web-export.md
   * §Pipelines): `auto` (the default) picks at the adapter, `async` on a
   * mobile GPU and `sync` elsewhere (src/web/worker/device.ts `choose`); `sync`
   * with createRenderPipeline when a pass first needs one; `async` with
   * createRenderPipelineAsync, the frame's draws of one still compiling
   * skipped; `prewarm`, only the warm-up behind the gate's. On a Pixel 10
   * sync left the page without a frame for about 23 s behind the gate; on
   * Chrome/Metal with a cold shader cache async made the first frame of a
   * small game 2.5-5x later (the tables in §Pipelines).
   */
  readonly pipelines: "auto" | "sync" | "async" | "prewarm";
  /**
   * Who draws the loading screen (og.loading, docs/web-export.md §Loading
   * events): `engine` (the default) the splash until the first frame;
   * `game` the splash while the engine boots, then the game's own frames
   * until og.loading.done; `page` the hosting page, the canvas hidden
   * until og.loading.done.
   */
  readonly loading: "engine" | "game" | "page";
  /** The splash's caption per boot stage (`fetch`, `transcode`, `prime`, `present`); null: "Loading". */
  readonly loadingLabels: Readonly<Record<string, string>> | null;
  /**
   * The asset base (docs/web-export.md §Asset base): the URL whose
   * `cooked/` the page boots from instead of its own directory, an https
   * origin (a CDN) or http on localhost; `og build --assets`, else
   * project.ts `publish { assets }`, as og checked it. Null: next to the page.
   */
  readonly assets: string | null;
  /**
   * The content base og.load.data reads catalogs from (guide loading §14),
   * an https origin or http on localhost; `og build --content`, else
   * project.ts `publish { content }`. Null: a data load fails `unavailable`.
   */
  readonly content: string | null;
  /**
   * Where a publish build's split engine modules come from (docs/web-export.md
   * §Modules): `cdn` (the default) the engine version's directory on
   * origingame.ai, fetched in CORS mode; `local` copied into the output's
   * `modules/`, for an offline or self-hosted build (`og build --modules local`).
   */
  readonly modules: "cdn" | "local";
}

/** A game's profile, its creation form's as the cook records it (`profile` in cooked/bundle.ogb, og-bundle's look::Profile). */
export type GameProfile = "2d" | "3d";

export interface ProjectSettings {
  readonly name: string;
  readonly id: string;
  /** The engine version og-project.json pins. */
  readonly engine: string;
  readonly startup?: CheckedProject["startup"];
  readonly publish: PublishSettings;
}

export const DEFAULT_PUBLISH: PublishSettings = {
  probe: "player",
  isolation: "preferred",
  orientation: "any",
  fit: "fill",
  aspect: null,
  aspectMin: null,
  aspectMax: null,
  dprCap: 2,
  fullscreen: "off",
  gate: "tap",
  madeWith: true,
  icon: null,
  shortName: null,
  telemetry: "on",
  pipelines: "auto",
  loading: "engine",
  loadingLabels: null,
  assets: null,
  content: null,
  modules: "cdn",
};

/** The checked bootstrap snapshot plus publish defaults; requires matching og. */
export function settingsOf(project: string): ProjectSettings {
  const checked = readProject(project);
  return {
    name: checked?.input.name ?? "Origin Engine game",
    id: checked?.input.id ?? "game",
    engine: checked?.engine ?? ENGINE_VERSION,
    ...(checked ? {startup: checked.startup} : {}),
    publish: {...DEFAULT_PUBLISH, ...checked?.publish},
  };
}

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

/** og-build.json (docs/web-export.md §The manifest). */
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
   * Which engine module `wasm` is (docs/web-export.md §Variants): `full`
   * (a dev build: every member, both physics profiles), or `publish`, the
   * one publish module every game ships, 2D or 3D, whose capabilities
   * (both physics simulations, the 3D world) are split modules loaded on
   * first use. The lanes variant, when there is one, is its twin with wasm
   * atomics. The game's profile is `game.profile`.
   */
  readonly variant: "full" | "publish";
  /**
   * The lanes variant (docs/web-export.md §Lanes): the same engine built with
   * wasm atomics, which the shell boots instead when the page is cross-origin
   * isolated. Null when the build has none (a dev build, isolation "off").
   */
  readonly lanes: { readonly glue: string; readonly wasm: string } | null;
  /**
   * A publish build's content-hashed names (docs/web-export.md
   * §Content-hashed names): each file's own name to the name it is served
   * by (`"game.js": "game.3f2a9c1e04b7.js"`); empty for a dev build.
   */
  readonly names: Readonly<Record<string, string>>;
  /** Font-pack faces explicitly fetched before start, with their raw byte sizes. Absent in older builds. */
  readonly fontPreloads?: readonly BuildFile[];
  readonly probe: { readonly engineBuild: string; readonly build: string; readonly members: readonly string[] };
  readonly crossOriginIsolation: "required" | "preferred" | "off";
  /**
   * Where the package is served from (docs/web-export.md §Asset base):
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
   * A split engine's modules (docs/web-export.md §Modules): `referenced`, the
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
   * The build's source maps (docs/web-export.md §Source maps): `build`, the
   * id the shell's crash reports carry (`build`), and each bundle's map. A
   * dev build serves them beside the bundles; a publish build writes them
   * under `sourcemaps/` for the platform to store privately: they are not in
   * `files` or `version`, nor precached, and a host must not serve them.
   */
  readonly sourcemaps: { readonly build: string; readonly served: boolean; readonly maps: ReadonlyArray<{ readonly bundle: string; readonly file: string; readonly map: string; readonly sha256: string }> };
  /** The Player protocol the shell speaks and over which transports (origingame docs/player-protocol.md §The top-level engine page). */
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

/** A cooked manifest's streaming groups and the files of their outputs (written by og cook; crates/og-bundle/src/runtime.rs). */
export function streamGroupsOf(manifest: BundleManifest): { groups: Array<{ name: string; file: string; priority: number; memory: number; assets: string[] }>; grouped: string[] } {
  const groups = manifest.streams.map((g) => ({
    name: g.name,
    file: g.file,
    priority: g.priority,
    memory: g.memory,
    assets: [...g.assets],
  }));
  const grouped: string[] = [];
  const standalone = new Set<string>();
  for (const output of manifest.outputs) {
    if (output.group !== undefined) grouped.push(output.file);
    else standalone.add(output.file);
  }
  return { groups, grouped: [...new Set(grouped)].filter((file) => !standalone.has(file)) };
}

/** Explicit font-pack faces the cook placed in the boot (paths under the export). */
function preloadsOf(manifest: BundleManifest): Set<string> {
  return new Set(manifest.preload.map((file) => `cooked/${file}`));
}

/** Files, raw bytes and compressed bytes (the size table's codec). */
export interface DownloadSum {
  readonly files: number;
  readonly bytes: number;
  readonly compressed: number;
}

/**
 * What a player downloads, as the size gate counts it (each file's size in
 * the size table's codec, SizeRow.codec): the boot of each page the
 * build serves, everything fetched before its first frame, and what comes
 * later. A page takes one engine module: the lanes module when the page is
 * cross-origin isolated and the build ships it, else the single-threaded
 * one (docs/web-export.md §Lanes). `total` (every file of the directory)
 * is none of these: it counts both engine modules, the licences, the icons
 * and the manifest.
 */
export interface Downloads {
  /** The boot of the single-threaded page, and of the lanes page when the build ships lanes. */
  readonly boot: { readonly single: DownloadBoot; readonly lanes: DownloadBoot | null };
  readonly later: {
    /** Each streaming group's pack, fetched when its group loads. */
    readonly packs: DownloadSum;
    /** The chunks of the sounds cooked in chunks after their first, fetched ahead of their playheads. */
    readonly chunks: DownloadSum;
    /** Streamed textures' whole chains (`<id>#mips`), fetched when a texture is big on screen. */
    readonly mips: DownloadSum;
    /** Font packs' faces (`<id>.face.ogb`), fetched when the locale or a frame's text needs them. */
    readonly fonts: DownloadSum;
    /** The AudioWorklet and the audio decoder's Worker, fetched once audio starts. */
    readonly worklet: DownloadSum;
    /** Streamed videos' indexes and chunks (`<id>#stream`, its renditions and their chunks), fetched as players need them. */
    readonly videos: DownloadSum;
    /** The AV1 fallback decoder (av1/og-av1.wasm), fetched only where WebCodecs cannot decode AV1. */
    readonly av1: DownloadSum;
    /**
     * The single-threaded page's split engine modules the game does not
     * reference (`modules/`), each fetched on its first call; the ones it
     * references are its boot's `engine`. Only a build that carries its
     * modules (`--modules local`) counts them: a CDN's are no file of it.
     */
    readonly modules: DownloadSum;
    /** The service worker, the web manifest and the icons (a publish build's PWA, after the first frame). */
    readonly pwa: DownloadSum;
  };
}

/** One page's boot: its total and its parts. */
export interface DownloadBoot extends DownloadSum {
  /** The page's engine module and the split modules the game references (og-build.json `modules`), which it puts in place before the first tick. */
  readonly engine: DownloadSum;
  /** The cooked first group (everything no streaming group holds; a chunked sound's first chunk is its own output). */
  readonly cooked: DownloadSum;
  /** index.html, shell.css, install.js, play.js, game.js. */
  readonly shell: DownloadSum;
  /** The Basis transcoder (fetched when the first group has Basis textures). */
  readonly basis: DownloadSum;
}

/** What each page of a build downloads (Downloads), from its size table and the split modules the game references. */
export function downloadsOf(files: readonly SizeRow[], preloads: ReadonlySet<string> = new Set(), referenced: ReadonlySet<string> = new Set(), delivery: ReadonlySet<string> = new Set()): Downloads {
  // A content-hashed file counts under its plain name.
  const rows = files.map((f) => {
    const path = f.path.split("\\").join("/");
    return { ...f, path: path.slice(0, path.lastIndexOf("/") + 1) + unhashed(path.slice(path.lastIndexOf("/") + 1)) };
  });
  const sum = (test: (path: string) => boolean): DownloadSum =>
    rows.filter((f) => test(f.path)).reduce((a, f) => ({ files: a.files + 1, bytes: a.bytes + f.bytes, compressed: a.compressed + f.compressed }), { files: 0, bytes: 0, compressed: 0 });
  const add = (...parts: DownloadSum[]): DownloadSum => parts.reduce((a, b) => ({ files: a.files + b.files, bytes: a.bytes + b.bytes, compressed: a.compressed + b.compressed }), { files: 0, bytes: 0, compressed: 0 });
  const isPack = (p: string) => delivery.has(p) || /^cooked\/(?:delivery\/[^/]+\/)?stream\/.+\.ogb$/.test(p) || p === MOTION_MODEL;
  const isVideo = (p: string) => !isPack(p) && p.startsWith("cooked/") && VIDEO_STREAM.test(p);
  const cooked = sum((p) => p.startsWith("cooked/") && !isPack(p) && !SOUND_CHUNK.test(p) && !TEXTURE_MIPS.test(p) && (!FONT_FACE.test(p) || preloads.has(p)) && !isVideo(p));
  const shell = sum((p) => /^(index\.html|shell\.css|install\.js|play\.js|game\.js)$/.test(p));
  const basis = sum((p) => /^basis\/basis_transcoder\.(js|wasm)$/.test(p));
  const page = (engine: DownloadSum): DownloadBoot => ({ ...add(engine, cooked, shell, basis), engine, cooked, shell, basis });
  // A split module, `modules/<name>.wasm` once unhashed, of the single-threaded (`modules`) or lanes (`modules-lanes`) engine.
  const splitOf = (dir: string, p: string) => (SPLIT_MODULE.test(p) && p.startsWith(`${dir}/`) ? p.slice(dir.length + 1, -".wasm".length) : null);
  const booted = (dir: string, p: string) => referenced.has(splitOf(dir, p) ?? "");
  const lanes = sum((p) => LANES_ENGINE.test(p) || booted("modules-lanes", p));
  return {
    boot: { single: page(sum((p) => SINGLE_ENGINE.test(p) || booted("modules", p))), lanes: lanes.files > 0 ? page(lanes) : null },
    later: {
      packs: sum(isPack),
      chunks: sum((p) => !isPack(p) && SOUND_CHUNK.test(p)),
      mips: sum((p) => !isPack(p) && TEXTURE_MIPS.test(p)),
      fonts: sum((p) => !isPack(p) && FONT_FACE.test(p) && !preloads.has(p)),
      worklet: sum((p) => p === "audio-worklet.js" || p === "audio-decoder.js"),
      videos: sum(isVideo),
      av1: sum((p) => p.startsWith("av1/")),
      modules: sum((p) => splitOf("modules", p) !== null && !booted("modules", p)),
      pwa: sum((p) => p === "sw.js" || p === "manifest.webmanifest" || p.startsWith("icons/")),
    },
  };
}

/**
 * The service worker's lists (`OG_SW` without its version) for a publish
 * build's file paths: `files`, precached at install, and each engine
 * variant's (`single`, `lanes`: its primary and every split module the
 * build carries, `modules/` or `modules-lanes/`, so an offline or
 * self-hosted page has each module its game may call); `lazy`, cached when
 * the engine first fetches them: the streaming groups' packs, a long
 * sound's chunks, a streamed texture's whole chain (`<id>#mips`, read when
 * it is big on screen), a streamed video's index and chunks (a page fetches
 * the main stream or one rendition: HEVC or H.264 where WebCodecs decodes
 * no AV1, else the 720p one on the AV1 fallback; of it only the chunks its
 * players reach) and the fallback decoder. A CDN build's modules are no
 * file of the build: webBuild adds them by URL.
 */
export function serviceWorkerLists(paths: readonly string[], packs: ReadonlySet<string>, preloads: ReadonlySet<string> = new Set()): { files: string[]; lazy: string[]; single: string[]; lanes: string[] } {
  const onDemand = (f: string) => packs.has(f) || SOUND_CHUNK.test(f) || TEXTURE_MIPS.test(f) || (FONT_FACE.test(f) && !preloads.has(f)) || (f.startsWith("cooked/") && VIDEO_STREAM.test(f)) || f.startsWith("av1/");
  const precache = paths.filter((f) => !NOT_PRECACHED.test(f) && !onDemand(f));
  const isSingle = (f: string) => SINGLE_ENGINE.test(f) || (SPLIT_MODULE.test(f) && f.startsWith("modules/"));
  const isLanes = (f: string) => LANES_ENGINE.test(f) || (SPLIT_MODULE.test(f) && f.startsWith("modules-lanes/"));
  return {
    files: ["./", ...precache.filter((f) => !isSingle(f) && !isLanes(f))],
    lazy: paths.filter(onDemand).sort(),
    single: precache.filter(isSingle),
    lanes: precache.filter(isLanes),
  };
}

/** The download lines `og build` prints under its size table. */
export function downloadLines(d: Downloads, codec: SizeRow["codec"]): string {
  const kb = (n: number) => `${(n / 1000).toFixed(1)} kB`;
  const boot = (name: string, b: DownloadBoot) =>
    `  ${name.padEnd(30)} ${String(b.files).padStart(4)} files  ${String(b.compressed).padStart(10)} B  (engine ${kb(b.engine.compressed)}, cooked ${kb(b.cooked.compressed)}, shell ${kb(b.shell.compressed)}, basis ${kb(b.basis.compressed)})`;
  const lines = [`download (${codec}, what a player fetches):`];
  if (d.boot.lanes) lines.push(boot("boot, lanes page (isolated)", d.boot.lanes));
  lines.push(boot("boot, single-threaded page", d.boot.single));
  const later = [
    d.later.modules.files ? `${d.later.modules.files} split engine modules ${d.later.modules.compressed} B (single-threaded, on their first call)` : "",
    d.later.packs.files ? `${d.later.packs.files} streaming packs ${d.later.packs.compressed} B (as their groups load)` : "",
    d.later.chunks.files ? `${d.later.chunks.files} sound chunks ${d.later.chunks.compressed} B (ahead of their playheads)` : "",
    d.later.mips.files ? `${d.later.mips.files} texture mip chains ${d.later.mips.compressed} B (when big on screen)` : "",
    d.later.fonts.files ? `${d.later.fonts.files} font-pack faces ${d.later.fonts.compressed} B (when the locale or its text needs them)` : "",
    d.later.worklet.files ? `the audio worklet and decoder ${d.later.worklet.compressed} B (once audio starts)` : "",
    d.later.pwa.files ? `the service worker and icons ${d.later.pwa.compressed} B` : "",
  ].filter(Boolean);
  if (later.length) lines.push(`  later: ${later.join("; ")}`);
  return lines.join("\n") + "\n";
}

export interface WebBuild {
  readonly ok: boolean;
  readonly out: string;
  readonly publish: boolean;
  readonly probe: { build: string; members: string[] } | null;
  readonly manifest?: BuildManifest;
  readonly reason?: string;
}

function walk(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir).sort()) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) out.push(...walk(path));
    else out.push(path);
  }
  return out;
}

/** Subresource Integrity metadata of `data`: `sha384-<base64>`, as the cook writes it (og-cook's `integrity`). */
export function integrityOf(data: Uint8Array | string): string {
  const h = new Bun.CryptoHasher("sha384");
  h.update(data);
  return `sha384-${h.digest("base64")}`;
}

function sha256(data: Uint8Array | string): string {
  const h = new Bun.CryptoHasher("sha256");
  h.update(data);
  return h.digest("hex");
}

// Facts that depend only on a file's bytes and are slow to recompute (brotli
// -q 11 of an engine module takes a core for a minute or more; the host's
// hello needs a bun process that loads it) are kept by sha256 across builds,
// so a test that builds four times or a `og build` after an edit to game code
// pays for the engine once. They are kept in two places. The engine's own
// modules' are written when it is packed (ENGINE_FACTS, by `--engine-facts`),
// so the first build of a new install does not compute them; an install is
// never written to. Every other fact goes to the user's cache directory
// (factsFile), which keeps its newest 2000 entries.
export const ENGINE_FACTS = join(ENGINE_ROOT, "dist", "build-facts.json");

/**
 * The file builds keep their facts in: `facts.json` in `OG_BUILD_CACHE`, or
 * in `~/.cache/origingame/build` (`%LOCALAPPDATA%\origingame\build`
 * without a home). Null when `OG_BUILD_CACHE` is `off` or empty, or there is
 * no directory to use: the build then recomputes.
 */
export function factsFile(env: Record<string, string | undefined> = process.env): string | null {
  const given = env.OG_BUILD_CACHE;
  if (given !== undefined) return given === "" || given === "off" ? null : join(given, "facts.json");
  if (env.HOME) return join(env.HOME, ".cache", "origingame", "build", "facts.json");
  if (env.LOCALAPPDATA) return join(env.LOCALAPPDATA, "origingame", "build", "facts.json");
  return null;
}

function factsIn(file: string | null): Record<string, unknown> {
  if (!file) return {};
  try {
    return JSON.parse(readFileSync(file, "utf8")) as Record<string, unknown>;
  } catch {
    return {};
  }
}

let shipped: Record<string, unknown> | null = null;
let cache: Record<string, unknown> | null = null;
/** A fact kept by an earlier build or packed with the engine, or undefined. */
export function factGet(key: string): unknown {
  cache ??= factsIn(factsFile());
  if (key in cache) return cache[key];
  shipped ??= factsIn(ENGINE_FACTS);
  return shipped[key];
}
/** Keeps a fact for later builds. A cache that cannot be written is not an error: the next build recomputes. */
export function factPut(key: string, value: unknown): void {
  const file = factsFile();
  // What another build wrote since this one read the file is kept: builds run side by side.
  cache = { ...cache, ...factsIn(file) };
  delete cache[key];
  cache[key] = value;
  const keys = Object.keys(cache);
  for (const k of keys.slice(0, Math.max(0, keys.length - 2000))) delete cache[k];
  if (!file) return;
  try {
    mkdirSync(dirname(file), { recursive: true });
    const part = `${file}.${process.pid}.part`;
    writeFileSync(part, JSON.stringify(cache));
    renameSync(part, file);
  } catch {
    // The build still succeeds; it only recomputes.
  }
}

/**
 * The facts of the engine's own modules, as a build of any game asks for
 * them: each web host file's compressed size and each host's probe. Written
 * to ENGINE_FACTS when the engine is packed (scripts/pack.sh).
 */
export async function engineFacts(): Promise<Record<string, unknown>> {
  const facts: Record<string, unknown> = {};
  const hosts: Array<[string, Array<"2d" | "3d">]> = [["web", ["2d", "3d"]], ["web-publish", ["2d", "3d"]]];
  for (const [name, profiles] of hosts) {
    const dir = join(ENGINE_ROOT, "dist", name);
    if (!existsSync(dir)) continue;
    const files = walk(dir).filter((path) => !path.endsWith(".d.ts") && !path.endsWith(".map"));
    const sizes = await sizesOfFiles(files, name !== "web");
    files.forEach((path, i) => {
      facts[sizeKey(sizes[i]!.codec, new Uint8Array(readFileSync(path)))] = { size: sizes[i]!.size, codec: sizes[i]!.codec };
    });
    const [glue, wasm] = [join(dir, "origin-engine.js"), join(dir, "origin-engine_bg.wasm")];
    for (const profile of profiles) {
      const probe = await probeOf(glue, wasm, profile);
      if (probe) facts[probeKey(glue, wasm, profile)] = probe;
      else process.stderr.write(`engine facts: dist/${name} did not answer its ${profile} probe; a game's first build reads it instead\n`);
    }
  }
  return facts;
}

function sizeKey(codec: SizeRow["codec"], bytes: Uint8Array): string {
  return `size:${codec}:${sha256(bytes)}`;
}

function probeKey(glue: string, wasm: string, profile: "2d" | "3d"): string {
  return `probe:${profile}:${sha256(new Uint8Array(readFileSync(glue)))}:${sha256(new Uint8Array(readFileSync(wasm)))}`;
}

/**
 * The brotli quality a build's sizes are measured at: 11, what a host serves
 * and the size gate counts, for a publish build; 5 for a development build.
 * Quality 11 of the 61 MB development engine takes a core for over five
 * minutes, quality 5 about 3 s (12.96 MB against -q 11's 9.85 MB). A
 * development build's sizes only orient: its engine is not the one a player
 * downloads, and its codec says it is not -q 11.
 */
function brotliQuality(publish: boolean): 11 | 5 {
  return publish ? 11 : 5;
}

/** Each file compressed as it is served, the files at once, one per core. */
async function sizesOfFiles(paths: readonly string[], publish: boolean): Promise<Array<{ bytes: number; size: number; codec: SizeRow["codec"] }>> {
  const sizes = new Array<{ bytes: number; size: number; codec: SizeRow["codec"] }>(paths.length);
  let next = 0;
  const worker = async () => {
    for (let i = next++; i < paths.length; i = next++) sizes[i] = await compressedSize(new Uint8Array(readFileSync(paths[i]!)), brotliQuality(publish));
  };
  const workers = Math.min(paths.length, availableParallelism());
  buildTrace("size-workers", { workers, files: paths.length });
  await Promise.all(Array.from({ length: workers }, worker));
  return sizes;
}

async function compressedSize(bytes: Uint8Array, quality: 11 | 5): Promise<{ bytes: number; size: number; codec: SizeRow["codec"] }> {
  const brotli = Boolean(Bun.which("brotli"));
  const codec: SizeRow["codec"] = brotli ? `brotli-${quality}` : "gzip-9";
  const key = sizeKey(codec, bytes);
  const hit = factGet(key) as { size: number; codec: SizeRow["codec"] } | undefined;
  buildTrace("size-fact", { key, hit: hit !== undefined, bytes: bytes.length });
  if (hit) return { bytes: bytes.length, ...hit };
  let out: { size: number; codec: SizeRow["codec"] } | null = null;
  if (brotli) {
    const p = Bun.spawn(["brotli", "-q", String(quality), "-c"], { stdin: bytes, stdout: "pipe", stderr: "ignore" });
    const [code, compressed] = await Promise.all([p.exited, new Response(p.stdout).arrayBuffer()]);
    if (code === 0) out = { size: compressed.byteLength, codec };
  }
  out ??= { size: Bun.gzipSync(bytes, { level: 9 }).length, codec: "gzip-9" };
  factPut(key, out);
  buildTrace("size-complete", { key, ...out });
  return { bytes: bytes.length, ...out };
}

/**
 * The probe build and members the copied web host serves: its own hello,
 * under bun, from an engine of the game's profile.
 */
async function probeOf(glue: string, wasm: string, profile: "2d" | "3d"): Promise<{ build: string; members: string[] } | null> {
  const key = probeKey(glue, wasm, profile);
  const hit = factGet(key) as { build: string; members: string[] } | undefined;
  buildTrace("probe-fact", { profile, hit: hit !== undefined });
  if (hit) return hit;
  const probe = await probeOfUncached(glue, wasm, profile);
  buildTrace("probe-complete", { profile, ok: probe !== null });
  if (probe) factPut(key, probe);
  return probe;
}

async function probeOfUncached(glue: string, wasm: string, profile: "2d" | "3d"): Promise<{ build: string; members: string[] } | null> {
  const script = `
    const glue = await import(${JSON.stringify(pathToFileURL(glue).href)});
    const { loadWebHost } = await import(${JSON.stringify(pathToFileURL(join(here, "..", "web", "host.ts")).href)});
    const { og } = await import(${JSON.stringify(pathToFileURL(join(here, "..", "index.ts")).href)});
    const { createEngine } = await import(${JSON.stringify(pathToFileURL(join(here, "..", "runtime.ts")).href)});
    const { readFileSync } = await import("node:fs");
    const { fileModuleHost } = await import(${JSON.stringify(pathToFileURL(join(here, "modules.ts")).href)});
    await loadWebHost(glue, readFileSync(${JSON.stringify(wasm)}), undefined, fileModuleHost(${JSON.stringify(dirname(wasm))}));
    const e = createEngine(og.game({}), {project: {profile: ${JSON.stringify(profile)}}});
    if (!e.ok) throw new Error(e.reason);
    const hello = JSON.parse(e.value.call(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "hello", params: {} }))).result;
    console.log(JSON.stringify({ build: hello.build, members: hello.members }));
  `;
  const r = Bun.spawnSync(["bun", "-e", script], { stdout: "pipe", stderr: "pipe" });
  if (r.exitCode !== 0) return null;
  const line = new TextDecoder().decode(r.stdout).trim().split("\n").pop() ?? "";
  try {
    return JSON.parse(line) as { build: string; members: string[] };
  } catch {
    return null;
  }
}

/** A PNG's width and height (its IHDR), or null when the bytes are not a PNG. */
export function pngSize(bytes: Uint8Array): { width: number; height: number } | null {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (bytes.length < 24 || sig.some((b, i) => bytes[i] !== b)) return null;
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return { width: v.getUint32(16), height: v.getUint32(20) };
}

/** `"16:9"` as a ratio, or null. */
export function aspectRatio(aspect: string | null): number | null {
  const m = aspect ? /^(\d+(?:\.\d+)?):(\d+(?:\.\d+)?)$/.exec(aspect) : null;
  if (!m) return null;
  const r = Number(m[1]) / Number(m[2]);
  return Number.isFinite(r) && r > 0 ? r : null;
}

const escapeHtml = (s: string) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

/** shell.css as a build writes it: the tokens, the shell's motions and its rules. */
export function shellCss(): string {
  return [shellTokens(), motionSubset(SHELL_MOTIONS), readFileSync(join(SHELL_DIR, "shell.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "").replace(/\n\s*/g, "\n").trim()].join("\n") + "\n";
}

/**
 * install.js: keeps Chromium's beforeinstallprompt, which fires before the shell's module has
 * booted (shell/page.ts installPwa offers it). A classic script in the head, so it runs first.
 */
export const INSTALL_SCRIPT = 'addEventListener("beforeinstallprompt",function(e){e.preventDefault();window.__ogInstallPrompt=e});\n';

/**
 * index.html: the shell's markup with its marks and configuration inlined, and no inline
 * script or style, so a Content-Security-Policy of `script-src 'self'` and `style-src 'self'`
 * serves it (docs/web-export.md §Hosting): its CSS is `css` (shell.css) and, with a manifest,
 * `install` (install.js) runs in the head. `play`, `css` and `install` are the served names.
 */
export function pageHtml(o: { settings: ProjectSettings; profile: GameProfile; publish: boolean; config: Record<string, unknown>; icon: string; pwa: boolean; play?: string; css?: string; install?: string }): string {
  const play = o.play ?? "play.js";
  // `<` cannot appear in the JSON's strings unescaped, so the script element cannot be closed early.
  const config = JSON.stringify(o.config).replace(/</g, "\\u003c");
  const title = escapeHtml(o.settings.name);
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content">
<meta name="og-engine" content="${escapeHtml(ENGINE_VERSION)}">
<meta name="og-build" content="${o.publish ? "publish" : "dev"}">
<meta name="og-profile" content="${o.profile}">
<meta name="og-player" content="${PLAYER_TRANSPORTS.join(" ")}">
<meta name="theme-color" content="#14161b">
<meta name="color-scheme" content="dark">
<meta name="mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
<meta name="apple-mobile-web-app-title" content="${escapeHtml(o.settings.publish.shortName ?? o.settings.name)}">
<title>${title}</title>
<link rel="icon" href="./${o.icon}">
<link rel="apple-touch-icon" href="./${o.icon}">
${o.pwa ? `<link rel="manifest" href="./manifest.webmanifest">\n<script src="./${o.install ?? "install.js"}"></script>\n` : ""}<link rel="stylesheet" href="./${o.css ?? "shell.css"}">
<link rel="modulepreload" href="./${play}">
</head>
<body>
<div id="og-stage"><canvas id="og-canvas" tabindex="0" aria-label="${title}"></canvas></div>
<div id="og-boot" class="og-layer" role="progressbar" aria-label="Loading" aria-valuemin="0" aria-valuemax="100">
<div id="og-backdrop" aria-hidden="true"></div>
${bootMark()}
<div class="og-boot-label" id="og-boot-label" aria-live="polite"></div>
</div>
<div id="og-gate" class="og-layer" hidden><button type="button">Play</button></div>
<div id="og-error" class="og-layer" role="alert" hidden>
<div class="og-card">
<h1></h1>
<p></p>
<details><summary>Log</summary><pre id="og-error-log"></pre></details>
<details hidden><summary>World</summary><pre id="og-error-dump"></pre></details>
<div class="og-actions"><button type="button" data-action="reload">Reload</button><button type="button" data-action="copy">Copy report</button></div>
</div>
</div>
<div id="og-install" role="dialog" aria-label="Install" hidden><span></span><button type="button"></button><button type="button"></button></div>
<button id="og-back" type="button" aria-label="Back" hidden><svg viewBox="0 0 24 24" aria-hidden="true"><path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="m15 6-6 6 6 6"/></svg><span>Back</span></button>
<a id="og-made-with" href="https://origingame.ai" target="_blank" rel="noopener"${o.settings.publish.madeWith ? "" : " hidden"}>${engineMark()}<span>Made with Origin Engine</span></a>
<script type="application/json" id="og-config">${config}</script>
<script type="module" src="./${play}"></script>
</body>
</html>
`;
}

/**
 * The `_headers` file: COOP/COEP when the project wants isolation, CORP and
 * caching always; each content-hashed file (`hashed`, its served paths) is
 * cached for a year, immutable: its name changes with its bytes.
 */
export function headersFile(isolation: PublishSettings["isolation"], hashed: readonly string[] = []): string {
  const lines = ["/*", "  Cross-Origin-Resource-Policy: cross-origin", "  X-Content-Type-Options: nosniff"];
  if (isolation !== "off") lines.push("  Cross-Origin-Opener-Policy: same-origin", "  Cross-Origin-Embedder-Policy: require-corp");
  lines.push(
    "/index.html",
    "  Cache-Control: no-cache",
    "/",
    "  Cache-Control: no-cache",
    "/sw.js",
    "  Cache-Control: no-cache",
    "/og-build.json",
    "  Cache-Control: no-cache",
    "/*.wasm",
    "  Content-Type: application/wasm",
    "/manifest.webmanifest",
    "  Content-Type: application/manifest+json",
  );
  for (const f of hashed) lines.push(`/${f}`, "  Cache-Control: public, max-age=31536000, immutable");
  return lines.join("\n") + "\n";
}

async function bundleScript(entry: string, minify: boolean): Promise<string | { error: string }> {
  const r = await Bun.build({ entrypoints: [entry], target: "browser", format: "esm", minify });
  if (!r.success) return { error: r.logs.map(String).join("\n") };
  return r.outputs[0]!.text();
}

/**
 * Where a build's source maps go (docs/web-export.md §Source maps): a dev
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

/** Files that never go into the service worker's precache (not fetched by the page). */
const NOT_PRECACHED = /(^|\/)(LICENSE|NOTICE|README\.md|_headers|origingame\.runtime\.json|og-build\.json|sw\.js|[^/]+\.map)$/;
/**
 * The lanes variant's files beside the publish module (dist/web-publish;
 * scripts/build.sh);
 * snippets/ holds wasm-bindgen-rayon's Worker module.
 */
const LANES_FILES = ["origin-engine-lanes.js", "origin-engine-lanes_bg.wasm", "snippets"] as const;
/** Each engine variant's own files: the service worker precaches the one its page boots. */
const SINGLE_ENGINE = /^origin-engine(\.[0-9a-f]{12})?(\.js|_bg(\.[0-9a-f]{12})?\.wasm)$/;
/** A streamed video's index and chunks (og-cook's output files of `<id>#stream`, its renditions `<id>#stream720`, `<id>#streamhevc` and `<id>#streamh264`, and each one's chunks `<stream>.<n>`). */
const VIDEO_STREAM = /\.stream(720|hevc|h264)?(\.\d+)?\.ogb$/;
const LANES_ENGINE = /^(origin-engine-lanes(\.[0-9a-f]{12})?(\.js|_bg(\.[0-9a-f]{12})?\.wasm)|snippets\/.*)$/;
/** Split engine WASM modules copied locally (`--modules local` or checkout builds). */
const SPLIT_MODULE = /^modules(?:-lanes)?\/.+\.wasm$/;

/**
 * The files a publish build names by content (docs/web-export.md
 * §Content-hashed names): every file the page or the engine Worker builds a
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
  "av1/og-av1.wasm",
  "av1/av1-worker.js",
] as const;
/** `game.js` named by its content, `game.<first 12 hex of sha256>.js`. */
export function hashedName(path: string, sha256hex: string): string {
  return path.replace(/(\.[^./]+)?$/, (ext) => `.${sha256hex.slice(0, 12)}${ext}`);
}

/** og.motion's model (og cook writes it for a project that uses og.motion): fetched in the background once the bundle is open (the manifest's motion entry), never in the boot bundle, cached then. */
const MOTION_MODEL = "cooked/motion/model.ogb";
/** A chunk of a sound cooked in chunks: fetched as its playhead nears it, cached then. */
const SOUND_CHUNK = /^cooked\/.*\.chunk\d+\.ogb$/;
/** A streamed texture's whole chain (og-cook's `<id>#mips`; its tail `<id>` boots): fetched when the texture is big on screen, cached then. */
const TEXTURE_MIPS = /^cooked\/.*[.#]mips\.ogb$/;
/** A font pack's face (og-cook's `<id>.face.ogb`, docs/ui.md §3.4): fetched when the locale's chain or a frame's text first needs it, cached then. */
const FONT_FACE = /^cooked\/.*\.face\.ogb$/;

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
  // only once it uses it (docs/web-export.md §Modules).
  const variant: BuildManifest["variant"] = publish ? "publish" : "full";
  const engineDir = join(ENGINE_ROOT, "dist", publish ? "web-publish" : "web");
  for (const f of ["origin-engine.js", "origin-engine_bg.wasm"]) {
    if (!existsSync(join(engineDir, f))) return fail(`${join(engineDir, f)} is missing: build the web host with \`bun run build\` in packages/engine (scripts/build.sh)`);
  }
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
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  replaced = true;

  // Source maps name the game's files relative to the project and the engine's as `@origingame/engine/<path>`.
  const game = await bundleGame(entry, join(out, "game.js"), live && !publish ? "web-live" : "web", publish, { root: project, ...mapOptions(out, "game.js", publish) });
  if (!game.ok) return fail(`bundling ${entry}: ${game.reason}`);
  for (const [file, src] of [["play.js", join(here, "..", "web", "play.ts")], ["audio-worklet.js", join(here, "..", "web", "audio-worklet.ts")]] as const) {
    const b = await bundleGame(src, join(out, file), "script", publish, { root: project, ...mapOptions(out, file, publish) });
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
      `og build: warning: ${join(engineDir, missingLanes[0]!)} is missing, so this build ships single-threaded (no lanes variant); \`bun run build\` in packages/engine builds it (scripts/build.sh, docs/web-export.md §Lanes)\n`,
    );
  }
  if (lanes) {
    for (const f of LANES_FILES) cpSync(join(engineDir, f), join(out, f), { recursive: true });
  }
  // A split engine's modules (docs/web-export.md §Modules): served from the
  // engine version's directory on the CDN, or copied here (`--modules
  // local`, and an engine built in a checkout, which no CDN serves yet).
  const referenced = publish ? referencedModules(project, bindingsJson as never, reachedGameFiles) : [];
  const splitOf = (dir: string): EngineModules | null => {
    const listing = join(engineDir, dir, "modules.json");
    if (!publish || !existsSync(listing)) return null;
    const listed = JSON.parse(readFileSync(listing, "utf8")) as Record<string, { file: string; base?: string; sha256?: string }>;
    const entries = Object.entries(listed);
    const cdn = p.modules === "cdn" ? entries[0]?.[1].base : undefined;
    if (!cdn) cpSync(join(engineDir, dir), join(out, dir), { recursive: true });
    rmSync(join(out, dir, "modules.json"), { force: true });
    const files = Object.fromEntries(entries.map(([m, e]) => [m, cdn ? basename(e.file) : e.file]));
    const hashes: Record<string, string> = {};
    for (const [m, e] of entries) {
      if (cdn) {
        if (typeof e.sha256 === "string" && e.sha256.length === 64) hashes[m] = e.sha256;
      } else {
        const localFile = join(out, e.file);
        if (existsSync(localFile)) hashes[m] = sha256(new Uint8Array(readFileSync(localFile)));
      }
    }
    return {
      base: cdn ?? "",
      files,
      referenced: referenced.filter((m) => m in listed),
      ...(Object.keys(hashes).length > 0 ? { hashes } : {}),
    };
  };
  const single = splitOf("modules");
  const laneModules = lanes ? splitOf("modules-lanes") : null;
  if (publish && p.modules === "cdn" && single && single.base === "") {
    process.stderr.write(`og build: note: this engine (${ENGINE_VERSION}) names no CDN for its modules (an engine built in a checkout), so they are copied into ${join(out, "modules")}\n`);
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
  const needsAv1 = Boolean(p.content) || usesRuntimeBundle || referenced.includes("video") || allManifests.some((m) => m.outputs.some((o) => o.type === "og.Video" || o.type === "og.VideoStream" || o.type === "og.VideoChunk" || VIDEO_STREAM.test(o.file)));
  if (needsBasis) cpSync(vendor, join(out, "basis"), { recursive: true });
  // The AV1 fallback decoder, fetched only by a browser without AV1 in WebCodecs (src/web/video.ts).
  const av1 = join(ENGINE_ROOT, "dist", "av1", "og-av1.wasm");
  const hasAv1 = needsAv1 && existsSync(av1);
  if (hasAv1) {
    cpSync(av1, join(out, "av1", "og-av1.wasm"));
    writeFileSync(join(out, "av1", "av1-worker.js"), av1WorkerSource());
  }
  // The shell's CSS, its install hook and the audio decoder's Worker are files, never inline
  // or `blob:`, so a strict Content-Security-Policy serves them (docs/web-export.md §Hosting).
  writeFileSync(join(out, "shell.css"), shellCss());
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
  if (existsSync(join(out, MOTION_MODEL))) packs.add(MOTION_MODEL);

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
    return !packs.has(path) && !SOUND_CHUNK.test(path) && !TEXTURE_MIPS.test(path) && (!FONT_FACE.test(path) || preloads.has(path)) && !VIDEO_STREAM.test(path);
  });
  const cookedBytes = firstGroup.filter((f) => basename(f) !== MANIFEST_FILE).reduce((n, f) => n + statSync(f).size, 0);
  // The build id a crash report names: the bundles whose stacks the maps resolve.
  const bundles = ["game.js", "play.js", "audio-worklet.js"];
  const buildId = sha256(bundles.map((f) => `${f}\0${sha256(new Uint8Array(readFileSync(join(out, served(f)))))}\n`).join("")).slice(0, 16);
  const checkedProject = readProject(project);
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
    ...(p.loading !== "engine" ? { bootScreen: p.loading } : {}),
    ...(p.loadingLabels ? { stageLabels: p.loadingLabels } : {}),
    serviceWorker: publish,
    expect: { wasm: wasmBytes, cooked: cookedBytes, lanes: lanes ? statSync(join(out, served("origin-engine-lanes_bg.wasm"))).size : 0 },
    files: names,
    // The package on its asset base: the boot fetches the manifest against
    // this integrity, and every other file against the manifest's.
    ...(p.assets ? { assets: { base: p.assets, manifest: integrityOf(new Uint8Array(readFileSync(join(out, "cooked", MANIFEST_FILE)))) } } : {}),
    ...(p.content ? { content: p.content } : {}),
    // The page resolves a module base given as "" against itself (shell/page.ts).
    ...(single ? { modules: { single, ...(laneModules ? { lanes: laneModules } : {}) } } : {}),
    ...(needsBasis ? {} : { noBasis: true }),
    ...(hasAv1 ? {} : { noAv1: true }),
  };
  writeFileSync(join(out, "index.html"), pageHtml({ settings, profile, publish, config, icon, pwa: publish, play: served("play.js"), css: served("shell.css"), install: served("install.js") }));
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
      background_color: "#14161b",
      theme_color: "#14161b",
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
    // The first group and every split module the build carries are precached; a streaming
    // group's pack, a sound's chunks, a texture's mip chain and a video's stream are cached
    // when the engine fetches them, and so is a CDN module the game does not reference.
    const rows = fileRows();
    const lists = serviceWorkerLists(rows.map((f) => f.path), packs, preloads);
    // Each file's content, so a new build's worker carries what did not change over from the old cache.
    const known = new Set([...lists.files, ...lists.single, ...lists.lanes, ...lists.lazy]);
    const hashes: Record<string, string> = Object.fromEntries(rows.filter((f) => known.has(f.path)).map((f) => [f.path, f.sha256.slice(0, 16)]));
    const addCdn = (m: EngineModules | null, target: string[]) => {
      if (!m || m.base === "") return;
      const refSet = new Set(m.referenced);
      const dir = m.base.endsWith("/") ? m.base : `${m.base}/`;
      for (const [name, file] of Object.entries(m.files)) {
        const url = new URL(file, dir).href;
        if (refSet.has(name)) target.push(url);
        else lists.lazy.push(url);
        const h = m.hashes?.[name];
        if (h) hashes[url] = h.slice(0, 16);
      }
    };
    addCdn(single, lists.single);
    addCdn(laneModules, lists.lanes);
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
    modules: single
      ? { referenced: single.referenced, base: single.base || "modules/", origin: single.base ? new URL(single.base).origin : null, local: single.base === "" }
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
