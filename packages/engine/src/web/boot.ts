// What the engine Worker's boot loads before the engine runs (worker.ts): the
// bundle's files fetched against a deadline and counted for the progress bar,
// its Basis textures transcoded for the renderer's formats (in a pool of
// Workers when there are many), and the fetcher, inflater, image decoder and
// video streams the wasm asks for what it loads later.

import { decodeBundleManifest, manifestIntegrityMap, MANIFEST_FILE, type BundleManifest } from "../bundle-manifest.ts";
import { decodeWire, encodeWire } from "../runtime/wire.ts";
import type { Result } from "../runtime/result.ts";
import type { VideoCapabilities, WebVideoStreamIndex } from "../../types/index.d.ts";
import type { WebGpuReport, WebPreparedTextures } from "../../types/internal.d.ts";
import { type BasisTranscoder, TEXTURE_FORMATS, type TextureFormat, VENDORED, loadBasisTranscoder, transcodeKtx2 } from "./basis.ts";
import { FETCH_CONCURRENCY, fetchResource } from "./fetch.js";
import type { WebExtras } from "./host.ts";
import { FALLBACK_URL, VideoStreams, type VideoDecoderChoice } from "./video.ts";
import { currentDevice } from "./worker/device.ts";

/** The trace's key for loads made before the engine exists (og-runtime's `BEFORE_ENGINE`). */
export const TRACE_BEFORE_ENGINE = 0xffffffff;

/** Where the runtime asks for a bundle's files: `<root>/cooked/<file>` (crates/og-runtime/src/world/assets.rs). */
export function cookedDir(root: string): string {
  return `${root.replace(/\/+$/, "")}/cooked`;
}

/** Bytes received so far by the boot, against what it expects. */
export class Received {
  loaded = 0;
  total: number;
  /** One file's: its total is the response's length when the response names it (not when it is encoded). */
  readonly fromResponse: boolean;
  constructor(total = 0, fromResponse = false) {
    this.total = total;
    this.fromResponse = fromResponse;
  }
  /** Fraction in [0, 1]; grows the total when more arrived than expected. */
  get value(): number {
    if (this.loaded > this.total) this.total = this.loaded;
    return this.total > 0 ? this.loaded / this.total : 0;
  }
}

/**
 * The device the engine renders with, for field telemetry: its limits,
 * features and fallback flag from the wasm (`og_web_gpu`), and its adapter's
 * vendor and architecture from the renderer's device. A fallback adapter
 * presents through a 2D canvas, so it has no WebGPU canvas configuration.
 */
export function deviceReport(glue: Pick<WebExtras, "og_web_gpu">, engine: number, canvas: OffscreenCanvas | undefined): Record<string, unknown> | null {
  let report: WebGpuReport | null = null;
  try {
    const bytes = glue.og_web_gpu?.(engine);
    report = bytes ? decodeWire<WebGpuReport | null>(bytes) : null;
  } catch {
    return null;
  }
  if (!report) return null;
  let info: { vendor?: unknown; architecture?: unknown; isFallbackAdapter?: unknown } = currentDevice()?.device.adapterInfo ?? {};
  try {
    const context = (canvas as unknown as { getContext(kind: string): { getConfiguration?(): { device?: { adapterInfo?: typeof info } } | null } | null } | undefined)?.getContext("webgpu");
    info = context?.getConfiguration?.()?.device?.adapterInfo ?? info;
  } catch {
    /* an older browser: limits and features only */
  }
  return { info: { vendor: info.vendor, architecture: info.architecture, isFallbackAdapter: report["fallback"] === true || info.isFallbackAdapter === true }, limits: report["limits"], features: report["features"] };
}

/**
 * A file of the bundle that did not arrive, told to the page (`{ type:
 * "load-failure", file, reason }`, field telemetry's load failures): `file`
 * is its path under `cooked/` (no origin), `reason` one of `http_<status>`,
 * `timeout` or `network` (no message text).
 */
export function loadFailure(url: string, e: unknown): { type: "load-failure"; file: string; reason: string } {
  const text = e instanceof Error ? `${e.name} ${e.message}` : String(e);
  const status = /HTTP (\d{3})/.exec(text)?.[1];
  const cooked = url.replace(/[?#].*$/, "").split("/cooked/");
  return {
    type: "load-failure",
    file: (cooked.length > 1 ? `cooked/${cooked[cooked.length - 1]}` : url.slice(url.lastIndexOf("/") + 1)).slice(0, 160),
    reason: status ? `http_${status}` : /timeout|abort/i.test(text) ? "timeout" : "network",
  };
}
const tellLoadFailure = (url: string, e: unknown) => {
  try {
    (globalThis as { postMessage?: (m: unknown) => void }).postMessage?.(loadFailure(url, e));
  } catch {
    /* no page to tell */
  }
};

/** Fork s63: the texture bytes one frame uploads at most (4 MB: a 32 MB frame was one 1.3-2.5 s GPU-process task on an RTX 3090). */
export const UPLOAD_BUDGET = 4 * 1024 * 1024;

/**
 * each boot stage's share of the progress bar, so it does not sit at 100 % once the
 * bytes are in: the download (wasm, bundle, fetch) 0-50 %, the Basis transcode 50-60 %, the first
 * tick 60-65 %, the first frame (its pipelines, counted ready of requested) 65-100 %: on a cold
 * driver a large scene's compile is most of the wait.
 */
export const BOOT_SPANS: Readonly<Record<string, readonly [number, number]>> = {
  wasm: [0, 0.5],
  bundle: [0, 0.5],
  fetch: [0, 0.5],
  transcode: [0.5, 0.6],
  ready: [0.6, 0.6],
  prime: [0.6, 0.65],
  present: [0.65, 1],
};

/** A stage's fraction (0 to 1) as a place on the whole bar. */
export function onBar(stage: string, value: number): number {
  const [a, b] = BOOT_SPANS[stage] ?? [0, 1];
  return a + (b - a) * Math.max(0, Math.min(1, value));
}

async function bytesOf(url: string, received?: Received, onChunk?: () => void, integrity?: string): Promise<Uint8Array> {
  let counted = 0;
  const response = await fetchResource(url, integrity ? { integrity } : {}, (loaded, total) => {
    if (received) {
      // Only this attempt's bytes are rolled back, not other concurrent files'.
      received.loaded += loaded - counted;
      if (received.fromResponse && total > 0) received.total = total;
    }
    counted = loaded;
    onChunk?.();
  });
  return new Uint8Array(await response.arrayBuffer());
}

export interface Preloaded {
  readonly files: number;
  readonly failed: number;
  /** Basis textures transcoded and handed to the wasm. */
  readonly textures: number;
  /**
   * The encodings they reached the renderer in, joined by `+` in the order
   * first used (`bc7+bc5` on desktop, `astc4x4` on Apple and most Android,
   * `etc2+eacrg11` elsewhere, `rgba8` without a renderer or compression).
   */
  readonly textureFormat: string;
}

/**
 * Streamed video's decoders for this Worker (video.ts): the decoder this
 * browser plays AV1 with, reported by og.video.capabilities; the rav1d
 * fallback module (`av1`, dist/av1/og-cap-av1.wasm by default) is fetched only
 * when WebCodecs cannot decode AV1, when a stream first plays. The engine
 * Worker fetches it through the shared loader and sends its bytes to the
 * decoder Worker (`worker`, av1/av1-worker.js beside a built page).
 */
export function installVideo(glue: WebExtras, choice: VideoDecoderChoice, av1: string | undefined, worker?: string): VideoStreams | null {
  if (!glue.og_web_install_video) return null;
  const streams = new VideoStreams(choice, av1 ?? FALLBACK_URL, worker ?? null);
  const capabilities: VideoCapabilities = {
    streamed: choice.name !== "none",
    decoder: choice.name,
    hardware: choice.hardware,
    maxWidth: choice.maxWidth,
    maxHeight: choice.maxHeight,
    codecs: choice.name === "none" ? [] : choice.name === "rav1d-wasm" ? [...choice.codecs, "av1"] : ["av1", ...choice.codecs],
  };
  const installed = decodeWire<Result<void>>(glue.og_web_install_video(
    (bytes) => {
      const { key, width, height, codec, config, table, chunkFrames } = decodeWire<WebVideoStreamIndex>(bytes);
      return streams.stream(key, width, height, 0, table, chunkFrames, codec, config);
    },
    (stream, player, frame, looped) => streams.want(player, stream, frame, looped),
    (stream, n, data) => streams.chunk(stream, n, data),
    (player) => streams.close(player),
    (stream, player) => streams.error(stream, player),
    encodeWire(capabilities),
  ));
  if (!installed.ok) throw new Error(`video decoder installation: ${installed.reason}`);
  return streams;
}

/** A fetched bundle whose Basis textures wait for the renderer's formats. */
export interface Fetched {
  readonly files: number;
  readonly failed: number;
  /** Outputs of streaming groups, left for their packs (fetched when a group loads). */
  readonly streamed: number;
  /**
   * Each cooked file's integrity, by its path under `cooked/`, when the
   * package came from an asset base (`manifest` integrity given): the
   * fetcher fetches every later file against it. Null otherwise.
   */
  readonly integrity: Readonly<Record<string, string>> | null;
  /**
   * Integrity maps by bundle directory (the root bundle and every preloaded
   * dependency bundle), so lazy/streamed files from dependency bundles are
   * verified against their own manifest pins.
   */
  readonly integrityByDir: Readonly<Record<string, Readonly<Record<string, string>>>>;
}

/** A fetched cooked file (or failure) staged in memory before WASM joins. */
export interface StagedFile {
  readonly path: string;
  readonly bytes?: Uint8Array;
  readonly integrity?: string;
  readonly error?: string;
}

/** Staged bundle files fetched in Track D before `og-core.wasm` finishes compiling. */
export interface StagedBundle {
  readonly fetched: Fetched;
  readonly staged: readonly StagedFile[];
}

/**
 * Track D of the 4-track Parallel DAG Web Boot: fetches `cooked/bundle.ogb`
 * and every boot cooked file into memory concurrently with WASM compilation,
 * GPU adapter probing, and Basis warmup. Commit into WASM at the join barrier
 * via {@link commitStagedBundle}.
 */
export async function stageBundle(
  root: string,
  progress: (value: number, stage: string) => void,
  received?: Received,
  manifestIntegrity?: string,
): Promise<StagedBundle> {
  const staged: StagedFile[] = [];
  const sink = {
    og_web_put_file(path: string, bytes: Uint8Array, integrity?: string) {
      staged.push(integrity === undefined ? { path, bytes } : { path, bytes, integrity });
    },
    og_web_fail_file(path: string, reason: string) {
      staged.push({ path, error: reason });
    },
  };
  const fetched = await preloadDirectory(sink, cookedDir(root), progress, received, manifestIntegrity, new Map());
  return { fetched, staged };
}

/** Flushes staged Track D cooked files into the instantiated WASM host at the DAG join barrier. */
export function commitStagedBundle(
  glue: Pick<WebExtras, "og_web_put_file" | "og_web_fail_file">,
  bundle: StagedBundle,
): Fetched {
  for (const entry of bundle.staged) {
    if (entry.bytes !== undefined) glue.og_web_put_file(entry.path, entry.bytes, entry.integrity);
    else if (entry.error !== undefined) glue.og_web_fail_file(entry.path, entry.error);
  }
  return bundle.fetched;
}

/**
 * Fetch the bundle under `root` into the wasm: stages all boot files via
 * {@link stageBundle} and commits them via {@link commitStagedBundle}.
 */
export async function preloadBundle(
  glue: Pick<WebExtras, "og_web_put_file" | "og_web_fail_file">,
  root: string,
  progress: (value: number, stage: string) => void,
  received?: Received,
  manifestIntegrity?: string,
): Promise<Fetched> {
  return commitStagedBundle(glue, await stageBundle(root, progress, received, manifestIntegrity));
}

async function preloadDirectory(
  glue: Pick<WebExtras, "og_web_put_file" | "og_web_fail_file">,
  dir: string,
  progress: (value: number, stage: string) => void,
  received: Received | undefined,
  manifestIntegrity: string | undefined,
  seen: Map<string, { pin: string | undefined; active: boolean }>,
): Promise<Fetched> {
  const previous = seen.get(dir);
  if (previous) {
    if (previous.active) throw new Error(`${dir}: delivery dependency cycle`);
    if (previous.pin && manifestIntegrity && previous.pin !== manifestIntegrity) throw new Error(`${dir}: conflicting delivery manifest pins`);
    if (!manifestIntegrity || previous.pin === manifestIntegrity) {
      return { files: 0, failed: 0, streamed: 0, integrity: null, integrityByDir: {} };
    }
  }
  seen.set(dir, { pin: manifestIntegrity, active: true });
  const manifestPath = `${dir}/${MANIFEST_FILE}`;
  let manifestBytes: Uint8Array;
  try {
    manifestBytes = await bytesOf(manifestPath, undefined, undefined, manifestIntegrity);
  } catch (e) {
    tellLoadFailure(manifestPath, e);
    const hint = manifestIntegrity ? "the asset base must serve this build's cooked/ (og-build.json `assets`)" : "rebuild with og build and serve its complete output together";
    glue.og_web_fail_file(manifestPath, `cannot fetch ${manifestPath} (${e instanceof Error ? e.message : String(e)}); ${hint}`);
    seen.set(dir, { pin: manifestIntegrity, active: false });
    return { files: 0, failed: 1, streamed: 0, integrity: null, integrityByDir: {} };
  }
  glue.og_web_put_file(manifestPath, manifestBytes, manifestIntegrity);
  let decoded: BundleManifest;
  try {
    decoded = decodeBundleManifest(manifestBytes);
  } catch (e) {
    throw new Error(`${manifestPath}: ${e instanceof Error ? e.message : String(e)}`);
  }
  // A package from an asset base: every file against the manifest's integrity.
  const integrity: Record<string, string> | null = manifestIntegrity ? manifestIntegrityMap(decoded) : null;
  const integrityByDir: Record<string, Readonly<Record<string, string>>> = {};
  if (integrity) integrityByDir[dir] = integrity;
  let dependencyFiles = 0;
  let dependencyFailures = 0;
  let dependencyStreamed = 0;
  const suffix = `/${MANIFEST_FILE}`;
  for (const requirement of decoded.requires) {
    if (!requirement.file.endsWith(suffix) || requirement.file.startsWith("/") || /[:\\?#]/.test(requirement.file)) throw new Error(`${manifestPath}: invalid delivery manifest path ${requirement.file}`);
    const url = new URL(requirement.file, new URL(`${dir}/`, "https://engine.invalid/"));
    const path = dir.includes("://") ? url.href : dir.startsWith("/") ? url.pathname : url.pathname.slice(1);
    const dependency = await preloadDirectory(glue, path.slice(0, -suffix.length), progress, received, requirement.integrity || undefined, seen);
    dependencyFiles += dependency.files;
    dependencyFailures += dependency.failed;
    dependencyStreamed += dependency.streamed;
    Object.assign(integrityByDir, dependency.integrityByDir);
  }
  // A long sound's chunks (og.SoundChunk) are fetched as its playheads near
  // them, a streamed texture's whole chain (`#mips`) when it is big on screen.
  // The default UI's icon set, input glyphs and sounds (`<id>.later.ogb`) once
  // the bundle is open, and a font pack's faces (`<id>.face.ogb`) when the
  // locale's chain or a frame's text first needs them, unless the cook's
  // reference graph says the game may explicitly load them (before start);
  // its word dictionaries (`<pack>.<dictionary>.words.ogb`) once the bundle
  // is open.
  const preloads = new Set(decoded.preload);
  const listed = decoded.outputs.filter((o) => o.group === undefined && o.type !== "og.SoundChunk" && o.type !== "og.VideoStream" && o.type !== "og.VideoChunk" && !o.id.endsWith("#mips") && (!/\.(face|later)\.ogb$/.test(o.file) || preloads.has(o.file)) && !o.file.endsWith(".words.ogb"));
  const files = [...new Set(listed.map((o) => o.file))];
  let fetched = 0;
  let failed = 0;
  // At most FETCH_CONCURRENCY in flight: a bundle of thousands of files
  // fetched all at once fails some with "Failed to fetch" (Chrome runs out
  // of sockets and buffers).
  let next = 0;
  const one = async (file: string) => {
    const path = `${dir}/${file}`;
    try {
      const pin = integrity?.[file];
      const bytes = await bytesOf(path, received, received ? () => progress(received.value, "fetch") : undefined, pin);
      glue.og_web_put_file(path, bytes, pin);
    } catch (e) {
      failed++;
      tellLoadFailure(path, e);
      glue.og_web_fail_file(path, `cannot fetch ${path} (${e instanceof Error ? e.message : String(e)})`);
    }
    ++fetched;
    if (!received) progress(0.1 + 0.7 * (fetched / Math.max(1, files.length)), "fetch");
  };
  await Promise.all(
    Array.from({ length: Math.min(FETCH_CONCURRENCY, files.length) }, async () => {
      while (next < files.length) await one(files[next++]!);
    }),
  );
  seen.set(dir, { pin: manifestIntegrity, active: false });
  return { files: files.length - failed + dependencyFiles, failed: failed + dependencyFailures, streamed: decoded.outputs.length - listed.length + dependencyStreamed, integrity, integrityByDir };
}

/**
 * The boot's cache fill, once the renderer is attached: the engine asks for
 * every Basis texture of the game's bundle through its texture hook
 * (og_web_prepare_textures), as a model or og.load.texture asks for one
 * later, and this waits until the transcoders (`installTranscoder`) have
 * answered them all, so the first frame finds them prepared. Each reaches
 * the encoding the engine names for its kind on this device (BC7 and BC5 on
 * desktop GPUs, ASTC 4x4 on Apple and most Android, ETC2 and EAC RG11
 * elsewhere, RGBA8 last or without a renderer).
 */
export async function prepareTextures(glue: Pick<WebExtras, "og_web_prepare_textures">, engine: number, fetched: Fetched, progress: (value: number, stage: string) => void): Promise<Preloaded> {
  for (;;) {
    const s = decodeWire<WebPreparedTextures>(glue.og_web_prepare_textures(engine));
    progress((s.total - s.pending) / Math.max(1, s.total), "transcode");
    if (s.pending === 0) return { files: fetched.files, failed: fetched.failed, textures: s.total, textureFormat: s.formats || "rgba8" };
    await new Promise((ok) => setTimeout(ok, 4));
  }
}

/** A transcoding Worker's answer to a job; one with an `error` hands the job's bytes back (`ktx2`). */
type BasisAnswer = { type: "og-basis"; id: number; error?: string; ktx2?: Uint8Array; format: string; width: number; height: number; srgb: boolean; levels: Uint8Array; mipLevels: number };
/** What the helpers made of a job: a Worker's answer, or, for a job none did, the bytes left to do it with here (null: they went with a Worker that broke). */
type Helped = { answer: BasisAnswer } | { bytes: Uint8Array | null };

/** The transcoding Workers: up to 4, leaving two cores to the page and this Worker. */
function poolSize(): number {
  const cores = (globalThis as { navigator?: { hardwareConcurrency?: number } }).navigator?.hardwareConcurrency ?? 1;
  return Math.max(0, Math.min(4, cores - 2));
}

/**
 * One job on a transcoding Worker: its answer, or null when the Worker did not load or broke. The
 * Worker is a copy of the engine's, which also posts its console's lines (`log`) and what stops it
 * outside a job (`error`, `crash`): only the answer to this job is one. The Worker is given the
 * bytes themselves when they fill their buffer (no copy: the caller's array is left empty), unless
 * `keep`: its first job, which finds out whether it starts at all, is sent a copy.
 */
function askWorker(w: Worker, id: number, job: { readonly ktx2: Uint8Array; readonly target: string }, basis: { js: string; wasm: Uint8Array } | undefined, keep: boolean): Promise<BasisAnswer | null> {
  return new Promise((resolve) => {
    w.onmessage = (e: MessageEvent) => {
      const m = e.data as BasisAnswer | { type: "error" | "crash" | "log" };
      if (m.type === "og-basis" && m.id === id) resolve(m);
      else if (m.type === "error" || m.type === "crash") resolve(null);
    };
    w.onerror = () => resolve(null);
    const ktx2 =
      !keep &&
      job.ktx2.buffer instanceof ArrayBuffer &&
      job.ktx2.byteOffset === 0 &&
      job.ktx2.byteLength === job.ktx2.buffer.byteLength
        ? job.ktx2
        : job.ktx2.slice();
    w.postMessage({ type: "og-basis", id, ktx2, target: job.target, basis }, [ktx2.buffer]);
  });
}

/** This Worker as one of the transcoders' pool: a Basis transcode, answered with its levels (transferred), or with why not and the job's bytes back. */
let poolTranscoder: Promise<BasisTranscoder> | null = null;
export async function basisJob(data: { id: number; ktx2: Uint8Array; target: string; basis?: { js: string; wasm: Uint8Array } }): Promise<void> {
  try {
    poolTranscoder ??= data.basis ? loadBasisTranscoder(data.basis.js, data.basis.wasm) : loadBasisTranscoder();
    const out = transcodeKtx2(await poolTranscoder, data.ktx2, isTextureFormat(data.target) ? data.target : "rgba8");
    const levels = out.format === "rgba8" && out.levels.length <= 1 ? out.levels[0]! : concat(out.levels);
    (self as unknown as { postMessage(m: unknown, transfer: Transferable[]): void }).postMessage({ type: "og-basis", id: data.id, format: out.format, width: out.width, height: out.height, srgb: out.srgb, levels, mipLevels: out.levels.length }, [levels.buffer as ArrayBuffer]);
  } catch (e) {
    (self as unknown as { postMessage(m: unknown, transfer: Transferable[]): void }).postMessage({ type: "og-basis", id: data.id, error: e instanceof Error ? e.message : String(e), ktx2: data.ktx2 }, [data.ktx2.buffer]);
  }
}

/**
 * The Workers that transcode what the engine asks for: copies of this one, started when the first
 * Basis texture is asked for (another while every one is busy, up to the pool's size and at least
 * one) and kept, since a streaming game goes on asking. Done on this Worker a texture holds the
 * engine's frames for as long as it takes, and the first of them the transcoder's own start
 * besides. A job no Worker did is this Worker's to do, with the bytes it still has: where none
 * starts, where one answers that it could not, and after one broke (the job it broke on took its
 * bytes with it).
 */
/**
 * Track C of the 4-track Parallel DAG Web Boot: pre-fetches the Basis
 * transcoder `.wasm` bytes concurrently with WASM compile and bundle fetches
 * so the transcoder Worker pool starts without waiting on an extra network roundtrip.
 */
export async function warmBasisTranscoder(basis: { js: string; wasm: string } | undefined): Promise<Uint8Array | undefined> {
  try {
    const response = await fetchResource(basis?.wasm ?? VENDORED.wasm);
    return new Uint8Array(await response.arrayBuffer());
  } catch {
    return undefined;
  }
}

function transcodeHelpers(basis: { js: string; wasm: string } | undefined, preloadedWasm?: Uint8Array): (ktx2: Uint8Array, target: string) => Promise<Helped> {
  const url = (globalThis as { location?: { href: string } }).location?.href;
  const most = Math.max(1, poolSize());
  type Lane = { worker: Worker; initialized: boolean };
  const idle: Lane[] = [];
  const waiting: ((lane: Lane | null) => void)[] = [];
  let started = 0;
  let binary: Promise<Uint8Array> | undefined = preloadedWasm ? Promise.resolve(preloadedWasm) : undefined;
  let off = !url || typeof Worker !== "function";
  let asked = 0;
  const disable = () => {
    off = true;
    for (const lane of idle.splice(0)) lane.worker.terminate();
    for (const resume of waiting.splice(0)) resume(null);
  };
  // Keep one FIFO: a large texture must not hold smaller jobs on its lane
  // while another Worker is idle. Transfer bytes only after acquiring a lane.
  return async (ktx2, target): Promise<Helped> => {
    if (off) return { bytes: ktx2 };
    let mine: Lane | null | undefined = idle.pop();
    if (!mine && started < most) {
      try {
        mine = { worker: new Worker(url!, { type: "module" }), initialized: false };
        started++;
      } catch {
        disable();
        return { bytes: ktx2 };
      }
    }
    mine ??= await new Promise<Lane | null>((resolve) => waiting.push(resolve));
    if (!mine) return { bytes: ktx2 };
    let answer: BasisAnswer | null = null;
    try {
      // Fetch once on the engine Worker, under the same budget as assets,
      // even on pages without SAB; helper Workers receive bytes, not URLs.
      binary ??= fetchResource(basis?.wasm ?? VENDORED.wasm).then(async (r) => new Uint8Array(await r.arrayBuffer()));
      const init = mine.initialized ? undefined : { js: basis?.js ?? VENDORED.js, wasm: await binary };
      if (!off) answer = await askWorker(mine.worker, asked++, { ktx2, target }, init, !mine.initialized);
      mine.initialized = true;
    } catch {
      // The owning Worker reports transport errors if its fallback also fails.
    }
    if (!answer) disable();
    const resume = waiting.shift();
    if (off) mine.worker.terminate();
    else if (resume) resume(mine);
    else idle.push(mine);
    if (answer && !answer.error) return { answer };
    return { bytes: ktx2.byteLength > 0 ? ktx2 : (answer?.ktx2 ?? null) };
  };
}

function isTextureFormat(name: string): name is TextureFormat {
  return (TEXTURE_FORMATS as readonly string[]).includes(name);
}

function concat(parts: readonly Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

/**
 * The engine's Basis transcoder (og_web_set_transcoder): the one way a Basis
 * texture reaches the engine on the web, whichever bundle or pack it came
 * from, at the boot (`prepareTextures`), as a streaming group loads, for a
 * runtime bundle and after a device loss. The engine's texture hook hands
 * it a job (its key, the KTX2 bytes and the encoding the engine chose for
 * this device) and answers Pending until the job's levels come back. The
 * transcoding is other Workers' (`transcodeHelpers`), so no frame waits on
 * it; this Worker's own transcoder is only for a job none of them did.
 */
export function installTranscoder(
  glue: Pick<WebExtras, "og_web_set_transcoder" | "og_web_put_texture" | "og_web_put_texture_encoded" | "og_web_fail_texture" | "og_web_retry_texture">,
  basis: { js: string; wasm: string } | undefined,
  preloadedWasm?: Uint8Array,
): void {
  let transcoder: Promise<BasisTranscoder> | null = null;
  const loaded = (): Promise<BasisTranscoder> => {
    let loading = transcoder;
    if (!loading) {
      const started = basis ? loadBasisTranscoder(basis.js, preloadedWasm ?? basis.wasm) : loadBasisTranscoder(undefined, preloadedWasm);
      transcoder = loading = started;
      // A load that failed is not kept: the next texture tries again.
      started.catch(() => {
        if (transcoder === started) transcoder = null;
      });
    }
    return loading;
  };
  const helped = transcodeHelpers(basis, preloadedWasm);
  const transcode = async (key: string, ktx2: Uint8Array, target: string) => {
    const help = await helped(ktx2, target);
    let out: Pick<BasisAnswer, "format" | "width" | "height" | "srgb" | "levels" | "mipLevels">;
    if ("answer" in help) out = help.answer;
    else if (help.bytes) {
      const own = transcodeKtx2(await loaded(), help.bytes, isTextureFormat(target) ? target : "rgba8");
      out = { ...own, levels: own.format === "rgba8" && own.levels.length <= 1 ? own.levels[0]! : concat(own.levels), mipLevels: own.levels.length };
    } else {
      // Its bytes went with the Worker that broke: the engine hands the job over again, and with
      // the helpers off it is done here.
      glue.og_web_retry_texture(key);
      return;
    }
    const answer = decodeWire<Result<void>>(out.format === "rgba8" && out.mipLevels <= 1 ? glue.og_web_put_texture(key, out.width, out.height, out.levels, out.srgb) : glue.og_web_put_texture_encoded(key, out.format, out.width, out.height, out.srgb, out.levels));
    if (!answer.ok) throw new Error(answer.reason);
  };
  glue.og_web_set_transcoder((key, ktx2, target) => {
    transcode(key, ktx2, target).catch((e: unknown) => glue.og_web_fail_texture(key, e instanceof Error ? e.message : String(e)));
  });
}

/**
 * What the engine's fetcher does with a file it asks for after the boot: it
 * is handed over as fetched, against its bundle's integrity when it has one.
 * `landed` is told each time none is left on its way. Answers the paths handed
 * over so far, for the service worker that was not there to keep them.
 */
export function installFetcher(
  glue: WebExtras,
  integrity: Readonly<Record<string, string>> | null = null,
  preloadedByDir: Readonly<Record<string, Readonly<Record<string, string>>>> = {},
  landed: () => void = () => {},
): ReadonlySet<string> {
  const fetched = new Set<string>();
  const put = (path: string, bytes: Uint8Array, pin?: string) => glue.og_web_put_file(path, bytes, pin);
  let fetching = 0;
  // The default UI's pictures and sounds, dozens asked for at once, come one
  // after another in half the transport's slots: a font face the first frame
  // waits for finds one free.
  const ui = Array.from({ length: FETCH_CONCURRENCY / 2 }, () => Promise.resolve());
  let turn = 0;
  // Each bundle og.load.bundle opened (plus every dependency bundle preloaded
  // at boot), by its directory: its files' integrity, from its manifest.
  const opened = new Map<string, Readonly<Record<string, string>>>(Object.entries(preloadedByDir));
  const sriOf = (path: string): string | undefined => {
    for (let dir = path.slice(0, Math.max(0, path.lastIndexOf("/"))); dir; dir = dir.slice(0, Math.max(0, dir.lastIndexOf("/")))) {
      const listed = opened.get(dir);
      if (listed) return listed[path.slice(dir.length + 1)];
    }
    // A package from an asset base: its file under cooked/ against the manifest's integrity.
    return integrity ? integrity[path.slice(path.lastIndexOf("/cooked/") + "/cooked/".length)] : undefined;
  };
  glue.og_web_set_fetcher((path: string, given?: string) => {
    // Its bytes as they arrive, for og.stream.status's and og.load.progress's `received`.
    const got = glue.og_web_file_progress ? new Received(0, true) : undefined;
    const progress = got ? () => glue.og_web_file_progress!(path, got.loaded, got.total) : undefined;
    // Content catalogs and bundle manifests use the same integrity check,
    // after transient HTTP failures have been retried by the loader.
    const pin = given ?? sriOf(path);
    fetching++;
    const lane = path.endsWith(".later.ogb") ? turn++ % ui.length : -1;
    const done = (ui[lane] ?? Promise.resolve())
      .then(() => bytesOf(path, got, progress, pin))
      .then((bytes) => {
        const suffix = `/${MANIFEST_FILE}`;
        if (path.endsWith(suffix)) {
          try {
            opened.set(path.slice(0, -suffix.length), manifestIntegrityMap(decodeBundleManifest(bytes)));
          } catch {
            // One that does not parse fails its bundle in the engine.
          }
        }
        fetched.add(path);
        return put(path, bytes, pin);
      })
      .catch((e: unknown) => {
        tellLoadFailure(path, e);
        glue.og_web_fail_file(path, `cannot fetch ${path} (${e instanceof Error ? e.message : String(e)})`);
      })
      .finally(() => {
        if (--fetching === 0) landed();
      });
    if (lane >= 0) ui[lane] = done;
  });
  return fetched;
}

/** Copies only when backed by a SharedArrayBuffer (rejected by `new Blob`). */
function blobPart(bytes: Uint8Array): BlobPart {
  return bytes.buffer instanceof ArrayBuffer ? (bytes as Uint8Array<ArrayBuffer>) : new Uint8Array(bytes);
}

/**
 * Gives the engine the browser's DecompressionStream for zlib bytes (terrain
 * tiles): it inflates natively off the engine's work and answers by key; an
 * engine without it inflates in wasm within a frame budget.
 */
export function installInflater(glue: Pick<WebExtras, "og_web_set_inflater" | "og_web_put_inflated" | "og_web_fail_inflated">): boolean {
  const Stream = (globalThis as { DecompressionStream?: new (format: string) => TransformStream<Uint8Array, Uint8Array> }).DecompressionStream;
  const { og_web_set_inflater: set, og_web_put_inflated: put, og_web_fail_inflated: fail } = glue;
  if (!Stream || !set || !put || !fail) return false;
  set((key: number, bytes: Uint8Array) => {
    new Response(new Blob([blobPart(bytes)]).stream().pipeThrough(new Stream("deflate")))
      .arrayBuffer()
      .then(
        (b) => put(key, new Uint8Array(b)),
        (e: unknown) => fail(key, e instanceof Error ? e.message : String(e)),
      );
  });
  return true;
}

/**
 * An ImageBitmap's RGBA8 texels, straight alpha, read back through an
 * OffscreenCanvas; the bitmap is closed.
 */
function texels(bitmap: ImageBitmap, Canvas: new (w: number, h: number) => OffscreenCanvas): { width: number; height: number; rgba: Uint8Array } {
  const { width, height } = bitmap;
  const ctx = new Canvas(width, height).getContext("2d", { willReadFrequently: true }) as OffscreenCanvasRenderingContext2D | null;
  if (!ctx) throw new Error("no 2D context to read the image's texels");
  ctx.drawImage(bitmap, 0, 0);
  bitmap.close();
  return { width, height, rgba: new Uint8Array(ctx.getImageData(0, 0, width, height).data.buffer) };
}

/**
 * Gives the engine the browser's image decoders for og.load.imageData: a
 * PNG or JPEG becomes an ImageBitmap off the engine's work
 * (`createImageBitmap`, no colour conversion, alpha not premultiplied) and
 * its RGBA8 texels are read back through an OffscreenCanvas, answered by
 * key. Without it the engine has no decoder and such a load fails.
 */
export function installImageDecoder(glue: Pick<WebExtras, "og_web_set_image_decoder" | "og_web_put_image" | "og_web_fail_image">): boolean {
  const g = globalThis as { createImageBitmap?: (b: Blob, o?: Record<string, string>) => Promise<ImageBitmap>; OffscreenCanvas?: new (w: number, h: number) => OffscreenCanvas };
  const { og_web_set_image_decoder: set, og_web_put_image: put, og_web_fail_image: fail } = glue;
  if (!g.createImageBitmap || !g.OffscreenCanvas || !set || !put || !fail) return false;
  const decode = g.createImageBitmap;
  const Canvas = g.OffscreenCanvas;
  set((key: number, bytes: Uint8Array) => {
    decode(new Blob([blobPart(bytes)]), { premultiplyAlpha: "none", colorSpaceConversion: "none" })
      .then((bitmap) => {
        const t = texels(bitmap, Canvas);
        put(key, t.width, t.height, t.rgba);
      })
      .catch((e: unknown) => fail(key, `the browser could not decode it (${e instanceof Error ? e.message : String(e)})`));
  });
  return true;
}
