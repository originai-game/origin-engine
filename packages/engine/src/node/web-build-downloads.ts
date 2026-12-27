import type { BundleManifest } from "../bundle-manifest.ts";
import { unhashed } from "../sourcemap.ts";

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
export function preloadsOf(manifest: BundleManifest): Set<string> {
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
 * one. `total` (every file of the directory)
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
    /** Font packs' faces (`<id>.face.ogb`), fetched when the locale or a frame's text needs them, and their word dictionaries (`<pack>.<dictionary>.words.ogb`), fetched once the bundle is open. */
    readonly fonts: DownloadSum;
    /** The default UI's icon set, input glyphs and interaction sounds no code names (`<id>.later.ogb`), fetched once the bundle is open. */
    readonly ui: DownloadSum;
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
  const cooked = sum((p) => p.startsWith("cooked/") && !isPack(p) && !SOUND_CHUNK.test(p) && !TEXTURE_MIPS.test(p) && (!AFTER_BOOT.test(p) || preloads.has(p)) && !WORD_DICTIONARY.test(p) && !isVideo(p));
  const shell = sum((p) => /^(index\.html|shell\.css|install\.js|play\.js|game\.js)$/.test(p));
  const basis = sum((p) => /^basis\/basis_transcoder\.(js|wasm)$/.test(p));
  const page = (engine: DownloadSum): DownloadBoot => ({ ...add(engine, cooked, shell, basis), engine, cooked, shell, basis });
  // An explicit async capability sidecar (`capabilities/og-cap-<name>.wasm`).
  const capOf = (p: string) => {
    const m = /^capabilities\/og-cap-([a-z0-9]+)\.wasm$/.exec(p);
    return m ? m[1]! : null;
  };
  const booted = (p: string) => referenced.has(capOf(p) ?? "");
  const lanes = sum((p) => LANES_ENGINE.test(p) || booted(p));
  return {
    boot: { single: page(sum((p) => SINGLE_ENGINE.test(p) || booted(p))), lanes: lanes.files > 0 ? page(lanes) : null },
    later: {
      packs: sum(isPack),
      chunks: sum((p) => !isPack(p) && SOUND_CHUNK.test(p)),
      mips: sum((p) => !isPack(p) && TEXTURE_MIPS.test(p)),
      fonts: sum((p) => !isPack(p) && ((AFTER_BOOT.test(p) && !UI_LATER.test(p) && !preloads.has(p)) || WORD_DICTIONARY.test(p))),
      ui: sum((p) => !isPack(p) && UI_LATER.test(p) && !preloads.has(p)),
      worklet: sum((p) => p === "audio-worklet.js" || p === "audio-decoder.js"),
      videos: sum(isVideo),
      av1: sum((p) => p.startsWith("av1/")),
      modules: sum((p) => capOf(p) !== null && !booted(p)),
      pwa: sum((p) => p === "sw.js" || p === "manifest.webmanifest" || p.startsWith("icons/")),
    },
  };
}

/**
 * The service worker's lists (`OG_SW` without its version) for a publish
 * build's file paths: `files`, precached at install, and each engine
 * variant's (`single`, `lanes`); `optional`, the default UI's icons, input
 * glyphs and sounds and the capability modules the build carries, cached at
 * install too, which goes on without one that is missing; `lazy`, cached when
 * the engine first fetches them: the streaming groups' packs, a long
 * sound's chunks, a streamed texture's whole chain (`<id>#mips`, read when
 * it is big on screen), a streamed video's index and chunks (a page fetches
 * the main stream or one rendition: HEVC or H.264 where WebCodecs decodes
 * no AV1, else the 720p one on the AV1 fallback; of it only the chunks its
 * players reach), font packs' faces and word dictionaries and the
 * fallback decoder. A CDN build's capability modules are no
 * file of the build: webBuild adds them by URL.
 */
export function serviceWorkerLists(paths: readonly string[], packs: ReadonlySet<string>, preloads: ReadonlySet<string> = new Set()): { files: string[]; lazy: string[]; optional: string[]; single: string[]; lanes: string[] } {
  const onDemand = (f: string) => packs.has(f) || SOUND_CHUNK.test(f) || TEXTURE_MIPS.test(f) || (AFTER_BOOT.test(f) && !UI_LATER.test(f) && !preloads.has(f)) || WORD_DICTIONARY.test(f) || (f.startsWith("cooked/") && VIDEO_STREAM.test(f)) || f.startsWith("av1/");
  const precache = paths.filter((f) => !NOT_PRECACHED.test(f) && !onDemand(f));
  const own = [SINGLE_ENGINE, LANES_ENGINE, CAPABILITY_MODULE, UI_LATER];
  return {
    files: ["./", ...precache.filter((f) => preloads.has(f) || !own.some((r) => r.test(f)))],
    lazy: paths.filter(onDemand).sort(),
    optional: precache.filter((f) => (UI_LATER.test(f) || CAPABILITY_MODULE.test(f)) && !preloads.has(f)),
    single: precache.filter((f) => SINGLE_ENGINE.test(f)),
    lanes: precache.filter((f) => LANES_ENGINE.test(f)),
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
    d.later.fonts.files ? `${d.later.fonts.files} font-pack faces and word dictionaries ${d.later.fonts.compressed} B (when the locale or its text needs them)` : "",
    d.later.ui.files ? `${d.later.ui.files} default UI icons, glyphs and sounds ${d.later.ui.compressed} B (once the bundle is open)` : "",
    d.later.worklet.files ? `the audio worklet and decoder ${d.later.worklet.compressed} B (once audio starts)` : "",
    d.later.pwa.files ? `the service worker and icons ${d.later.pwa.compressed} B` : "",
  ].filter(Boolean);
  if (later.length) lines.push(`  later: ${later.join("; ")}`);
  return lines.join("\n") + "\n";
}

/** Files that never go into the service worker's precache (not fetched by the page). */
const NOT_PRECACHED = /^licences\/|(^|\/)(LICENSE|NOTICE|README\.md|_headers|origingame\.runtime\.json|og-build\.json|sw\.js|[^/]+\.map)$/;
/** Each engine variant's own files: the service worker precaches the one its page boots. */
const SINGLE_ENGINE = /^origin-engine(\.[0-9a-f]{12})?(\.js|_bg(\.[0-9a-f]{12})?\.wasm)$/;
/** A streamed video's index and chunks (og-cook's output files of `<id>#stream`, its renditions `<id>#stream720`, `<id>#streamhevc` and `<id>#streamh264`, and each one's chunks `<stream>.<n>`). */
export const VIDEO_STREAM = /\.stream(720|hevc|h264)?(\.\d+)?\.ogb$/;
const LANES_ENGINE = /^(origin-engine-lanes(\.[0-9a-f]{12})?(\.js|_bg(\.[0-9a-f]{12})?\.wasm)|snippets\/.*)$/;
/** Explicit async capability WASM sidecars copied locally (`capabilities/og-cap-*.wasm`). */
const CAPABILITY_MODULE = /^capabilities\/og-cap-[a-z0-9]+(\.[0-9a-f]{12})?\.wasm$/;
/** og.motion's model (og cook writes it for a project that uses og.motion): fetched in the background once the bundle is open (the manifest's motion entry), never in the boot bundle, cached then. */
export const MOTION_MODEL = "cooked/motion/model.ogb";
/** A chunk of a sound cooked in chunks: fetched as its playhead nears it, cached then. */
export const SOUND_CHUNK = /^cooked\/.*\.chunk\d+\.ogb$/;
/** A streamed texture's whole chain (og-cook's `<id>#mips`; its tail `<id>` boots): fetched when the texture is big on screen, cached then. */
export const TEXTURE_MIPS = /^cooked\/.*[.#]mips\.ogb$/;
/** A default UI asset no code names (og-cook's `<id>.later.ogb`): fetched once the bundle is open. */
const UI_LATER = /^cooked\/.*\.later\.ogb$/;
/** Those, and a font pack's face (og-cook's `<id>.face.ogb`), fetched when the locale's chain or a frame's text first needs it. The manifest's preloads boot all the same. */
export const AFTER_BOOT = /^cooked\/.*\.(face|later)\.ogb$/;
/** A font pack's ICU word dictionary (og-cook's `<pack>.<dictionary>.words.ogb`): fetched once the bundle is open, never in the boot, cached then. */
export const WORD_DICTIONARY = /^cooked\/.*\.words\.ogb$/;
