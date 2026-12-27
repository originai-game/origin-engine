// Streamed video on the web host: the engine
// Worker's side of every stream's decoders. The runtime hands each stream's
// index over once (`og_web_video_stream`'s hook: each frame's place in its
// chunk), then each chunk of AV1 units as it lands and lets it go once no
// player needs it (`chunk`; a decoder waits for a unit whose chunk is not
// here), and asks, for every
// player each frame, for the frame its player is at (`want`); the answer is
// a VideoFrame the renderer copies into the player's stream texture on the
// GPU (copyExternalImageToTexture) and closes, or null while nothing newer
// is decoded (the texture keeps its frame). Nothing here is waited on, and
// nothing it answers reaches the world: the player's time is the tick's.
//
// Two decoders, one plan (`planStep`, og-video's `stream::plan`):
//
// - WebCodecs' VideoDecoder, in this Worker, where the browser decodes AV1
//   (`VideoDecoder.isConfigSupported`): asynchronous, never blocks a frame.
//   Where it decodes no AV1 but decodes HEVC or H.264 (Safari on devices
//   without AV1 hardware), the runtime hands over that rendition of the
//   stream instead, with its codec string and its avcC or hvcC record, and
//   WebCodecs plays it the same way.
// - Otherwise rav1d built for wasm32-wasip1 (crates/og-video-wasm,
//   dist/av1/og-cap-av1.wasm), fetched only then, in a Worker of its own running
//   `av1WorkerSource()` (av1/av1-worker.js beside a built page, else a
//   `blob:` copy); it answers packed I420 planes, which become a VideoFrame
//   the browser converts on the GPU.
//
// Each decodes ahead of its player by up to AHEAD frames and, for a frame
// behind it or past the next key frame, starts again at the key frame at
// or before it; a looping player decodes on into frame 0.

import { fetchResource } from "./fetch.js";

/** Frames decoded ahead of the one wanted (VideoFrames hold decoder memory). */
export const AHEAD = 4;

/**
 * The decode plan, og-video's `stream::plan`: `"decode"` unit `pos` next,
 * `"idle"`, or a key frame to start again at. `has(f)`: frame f is decoded
 * or being decoded; `count`: how many are; `present(f)`: unit f's chunk is
 * here (a step whose unit is not waits: `"idle"`). Self-contained: the
 * fallback decoder Worker's source includes it.
 */
export function planStep(n: number, keys: ArrayLike<number>, pos: number, has: (f: number) => boolean, count: number, want: number, looped: boolean, ahead: number, present: (f: number) => boolean = () => true): "decode" | "idle" | number {
  want = Math.min(want, n - 1);
  if (has(want)) {
    if (count >= ahead || (pos >= n && !looped)) return "idle";
    if (pos >= n) return present(0) ? 0 : "idle";
    return present(pos) ? "decode" : "idle";
  }
  let key = keys[0]!;
  for (let i = 0; i < keys.length && keys[i]! <= want; i++) key = keys[i]!;
  if (want < pos || key > pos) return present(key) ? key : "idle";
  return present(pos) ? "decode" : "idle";
}

/**
 * The rav1d wasm module (`og-cap-av1.wasm`, a WASI reactor) instantiated from
 * its bytes, with the few WASI calls rav1d's std makes answered here: a
 * monotonic clock, its log to the console, no environment. Self-contained:
 * the fallback decoder Worker's source includes it (and `bun` runs it in
 * tests).
 */
export async function av1Module(bytes: BufferSource) {
  let memory: WebAssembly.Memory | null = null;
  const view = () => new DataView(memory!.buffer);
  const wasi = {
    environ_sizes_get: (count: number, size: number) => {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return 0;
    },
    environ_get: () => 0,
    clock_time_get: (_id: number, _precision: bigint, out: number) => {
      view().setBigUint64(out, BigInt(Math.round(performance.now() * 1e6)), true);
      return 0;
    },
    fd_write: (_fd: number, iovs: number, len: number, written: number) => {
      let n = 0;
      let text = "";
      for (let i = 0; i < len; i++) {
        const ptr = view().getUint32(iovs + i * 8, true);
        const l = view().getUint32(iovs + i * 8 + 4, true);
        text += new TextDecoder().decode(new Uint8Array(memory!.buffer, ptr, l));
        n += l;
      }
      if (text.trim()) console.warn(`og-av1: ${text.trim()}`);
      view().setUint32(written, n, true);
      return 0;
    },
    proc_exit: (code: number) => {
      throw new Error(`og-av1 exited with ${code}`);
    },
    sched_yield: () => 0,
  };
  const { instance } = (await WebAssembly.instantiate(bytes, { wasi_snapshot_preview1: wasi })) as unknown as WebAssembly.WebAssemblyInstantiatedSource;
  const x = instance.exports as Record<string, (...a: number[]) => number> & { memory: WebAssembly.Memory };
  memory = x.memory;
  return {
    open: (): number => x.og_av1_open!(),
    close: (h: number) => void x.og_av1_close!(h),
    flush: (h: number) => void x.og_av1_flush!(h),
    /** Decodes a unit: the picture it shows as packed I420 (a copy), or null for none; throws on a decoding error. */
    decode(h: number, unit: Uint8Array): { width: number; height: number; i420: Uint8Array } | null {
      const ptr = x.og_av1_alloc!(unit.length);
      new Uint8Array(memory!.buffer, ptr, unit.length).set(unit);
      const r = x.og_av1_decode!(h, ptr, unit.length);
      x.og_av1_free!(ptr, unit.length);
      if (r < 0) throw new Error("rav1d could not decode a unit");
      if (r === 0) return null;
      const width = x.og_av1_width!(h);
      const height = x.og_av1_height!(h);
      const cw = (width + 1) >> 1;
      const ch = (height + 1) >> 1;
      const len = width * height + 2 * cw * ch;
      return { width, height, i420: new Uint8Array(memory!.buffer, x.og_av1_picture!(h), len).slice() };
    },
  };
}

/**
 * A stream's units, held by chunk: frame n is in chunk `floor(n /
 * chunkFrames)` at `offset[n] .. offset[n] + size[n]` of its data, key
 * frames ascending in `keys`. Chunks land and go while it plays.
 */
export interface StreamUnits {
  readonly width: number;
  readonly height: number;
  readonly fps: number;
  readonly frames: number;
  /** An H.264 or HEVC rendition's codec string (`avc1.…`, `hvc1.…`); empty for AV1. */
  readonly codec: string;
  /** Its avcC or hvcC record, WebCodecs' `description`; empty for AV1. */
  readonly config: Uint8Array;
  /** offset (in its chunk), size, key (1 or 0) per frame. */
  readonly table: Uint32Array;
  /** Frames in each chunk but the last. */
  readonly chunkFrames: number;
  /** The chunks here, by index. */
  readonly chunks: Map<number, Uint8Array>;
  readonly keys: Uint32Array;
}

/** A stream's units from its index, no chunk here yet (as `og_web_video_stream`'s hook hands it over). */
export function streamUnits(width: number, height: number, fps: number, table: Uint32Array, chunkFrames: number, codec = "", config: Uint8Array = new Uint8Array(0)): StreamUnits {
  const frames = table.length / 3;
  const keys: number[] = [];
  for (let i = 0; i < frames; i++) if (table[i * 3 + 2]) keys.push(i);
  return { width, height, fps, frames, codec, config, table, chunkFrames: Math.max(1, chunkFrames), chunks: new Map(), keys: Uint32Array.from(keys) };
}

/** WebCodecs' configuration for a stream: AV1, or its rendition's codec with its record. */
export function decoderConfig(s: StreamUnits): VideoDecoderConfig {
  const base = { codedWidth: s.width, codedHeight: s.height, optimizeForLatency: true };
  return s.codec ? { ...base, codec: s.codec, description: s.config } : { ...base, codec: av1Codec(s.width, s.height) };
}

/**
 * The renditions' codecs a probe asks WebCodecs about, at 1080p: HEVC Main
 * at level 4.1 and H.264 High at 4.1, what the cook's libx265 and libx264
 * write for a stream up to 1920 wide.
 */
const RENDITION_PROBES = [
  ["hevc", "hvc1.1.6.L123.90"],
  ["h264", "avc1.640029"],
] as const;

/** Unit n while its chunk is here. */
function unitOf(s: StreamUnits, n: number): { data: Uint8Array; key: boolean } | null {
  const chunk = s.chunks.get(Math.floor(n / s.chunkFrames));
  if (!chunk) return null;
  const o = s.table[n * 3]!;
  return { data: chunk.subarray(o, o + s.table[n * 3 + 1]!), key: s.table[n * 3 + 2] === 1 };
}

/**
 * WebCodecs' codec string for a stream: AV1 main profile, 8-bit, a level
 * matching AV1 Annex A.3 MaxPicSize, MaxHSize and MaxVSize (covering portrait
 * 9:16 and packed-alpha 2× height frames cleanly).
 */
export function av1Codec(width: number, height: number): string {
  const area = width * height;
  const level =
    width <= 6144 && height <= 3456 && area <= 2_359_296 ? "08"
    : width <= 8192 && height <= 4352 && area <= 8_912_896 ? "12"
    : "16";
  return `av01.0.${level}M.08`;
}

/** The decoder this browser plays streams with, as og.video.capabilities reports it. */
export interface VideoDecoderChoice {
  readonly name: "webcodecs" | "rav1d-wasm" | "none";
  readonly hardware: boolean;
  /** The largest stream it plays in real time at 30 fps. */
  readonly maxWidth: number;
  readonly maxHeight: number;
  /** The renditions' codecs WebCodecs decodes here (`hevc`, `h264`), preferred first. */
  readonly codecs: readonly string[];
}

/**
 * The largest stream the rav1d wasm fallback decodes in real time at
 * 30 fps on one thread (og-video's `FALLBACK_MAX`; measured in Safari 27 on
 * Apple silicon: 720p 46 fps on worst-case footage, 1080p 19). A larger
 * stream plays its 720p rendition (`<id>#stream720`, which the cook adds).
 */
export const FALLBACK_MAX = { width: 1280, height: 720 } as const;

/** The fallback module in the package (a built page passes `av1/og-cap-av1.wasm` beside it). */
export const FALLBACK_URL = new URL("../../dist/av1/og-cap-av1.wasm", import.meta.url).href;

/** Which decoder this browser plays AV1 with, and which renditions' codecs WebCodecs decodes. */
export async function chooseDecoder(): Promise<VideoDecoderChoice> {
  const g = globalThis as { VideoDecoder?: typeof VideoDecoder; VideoFrame?: typeof VideoFrame };
  const codecs: string[] = [];
  if (g.VideoDecoder) {
    for (const [word, codec] of RENDITION_PROBES) {
      try {
        if ((await g.VideoDecoder.isConfigSupported({ codec, codedWidth: 1920, codedHeight: 1080 })).supported) codecs.push(word);
      } catch {
        /* not this one */
      }
    }
    try {
      const base = { codec: av1Codec(1920, 1080), codedWidth: 1920, codedHeight: 1080 };
      if ((await g.VideoDecoder.isConfigSupported(base)).supported) {
        const hw = await g.VideoDecoder.isConfigSupported({ ...base, hardwareAcceleration: "prefer-hardware" });
        return { name: "webcodecs", hardware: hw.supported === true, maxWidth: 3840, maxHeight: 2160, codecs };
      }
    } catch {
      /* fall back */
    }
  }
  // The fallback hands I420 planes to the browser as a VideoFrame.
  if (g.VideoFrame && typeof WebAssembly === "object") return { name: "rav1d-wasm", hardware: false, maxWidth: FALLBACK_MAX.width, maxHeight: FALLBACK_MAX.height, codecs };
  return { name: "none", hardware: false, maxWidth: 0, maxHeight: 0, codecs };
}

/** One player's decoder, as the runtime asks it each frame. */
interface Player {
  readonly stream: number;
  /** The frame to show for `frame` (the player is at it), or null when nothing newer is decoded. */
  want(frame: number, looped: boolean): VideoFrame | null;
  /** Fatal decoder error, if any, so the runtime can fall back or unblock stall waits. */
  error(): string | null;
  close(): void;
}

/** Frames decoded in order, each with its index: what a player keeps until it shows them. */
class Ready<T> {
  readonly items: Array<{ frame: number; value: T }> = [];
  readonly drop: (v: T) => void;
  constructor(drop: (v: T) => void) {
    this.drop = drop;
  }
  has(f: number): boolean {
    return this.items.some((i) => i.frame === f);
  }
  clear(): void {
    for (const i of this.items) this.drop(i.value);
    this.items.length = 0;
  }
  /** For a new wanted frame: the frames before it dropped, or all of them when it is not here. */
  moveTo(f: number): boolean {
    const at = this.items.findIndex((i) => i.frame === f);
    if (at < 0) {
      this.clear();
      return false;
    }
    for (const i of this.items.splice(0, at)) this.drop(i.value);
    return true;
  }
  /**
   * The frame to show for `want`: the newest one at or before it, in decode
   * order up to a loop's wrap; it and the ones before it leave the queue.
   */
  take(want: number): { frame: number; value: T } | null {
    let pick = -1;
    for (let i = 0; i < this.items.length; i++) {
      const f = this.items[i]!.frame;
      if (f > want || (i > 0 && f < this.items[i - 1]!.frame)) break;
      pick = i;
    }
    if (pick < 0) return null;
    const taken = this.items.splice(0, pick + 1);
    for (const i of taken.slice(0, -1)) this.drop(i.value);
    return taken[taken.length - 1]!;
  }
}

/** A player decoding with WebCodecs in this Worker. */
class WebCodecsPlayer implements Player {
  readonly stream: number;
  readonly #s: StreamUnits;
  readonly #decoder: VideoDecoder;
  readonly #ready = new Ready<VideoFrame>((f) => f.close());
  /** Units sent and not answered yet. */
  readonly #pending = new Set<number>();
  #pos = 0;
  #keepFrom = 0;
  #want = -1;
  #looped = false;
  #shown = -1;
  #error: string | null = null;

  constructor(stream: number, s: StreamUnits) {
    this.stream = stream;
    this.#s = s;
    this.#decoder = new VideoDecoder({
      output: (f) => this.#output(f),
      error: (err) => {
        this.#error = err instanceof Error ? err.message : String(err);
      },
    });
    this.#configure();
  }

  #configure(): void {
    try {
      this.#decoder.configure(decoderConfig(this.#s));
    } catch (err) {
      this.#error = err instanceof Error ? err.message : String(err);
    }
  }

  error(): string | null {
    return this.#error;
  }

  #output(f: VideoFrame): void {
    const n = f.timestamp;
    this.#pending.delete(n);
    if (n < this.#keepFrom && !this.#looped) f.close();
    else this.#ready.items.push({ frame: n, value: f });
    this.#pump();
  }

  #pump(): void {
    const s = this.#s;
    for (;;) {
      if (this.#error || this.#want < 0) return;
      const has = (f: number) => this.#ready.has(f) || this.#pending.has(f);
      const present = (f: number) => s.chunks.has(Math.floor(f / s.chunkFrames));
      const step = planStep(s.frames, s.keys, this.#pos, has, this.#ready.items.length + this.#pending.size, this.#want, this.#looped, AHEAD, present);
      if (step === "idle") return;
      if (typeof step === "number") {
        // A wrap goes on from frame 0 with what is ready; a seek starts over.
        if (this.#pos < s.frames || step !== 0) {
          try {
            this.#decoder.reset();
            this.#configure();
          } catch (err) {
            this.#error = err instanceof Error ? err.message : String(err);
            return;
          }
          this.#pending.clear();
          this.#ready.clear();
          this.#keepFrom = Math.min(this.#want, s.frames - 1);
        } else {
          this.#keepFrom = 0;
        }
        this.#pos = step;
      }
      const u = unitOf(s, this.#pos);
      if (!u) return;
      const n = this.#pos++;
      this.#pending.add(n);
      try {
        this.#decoder.decode(new EncodedVideoChunk({ type: u.key ? "key" : "delta", timestamp: n, data: u.data }));
      } catch (err) {
        this.#error = err instanceof Error ? err.message : String(err);
        return;
      }
    }
  }

  want(frame: number, looped: boolean): VideoFrame | null {
    frame = Math.min(frame, this.#s.frames - 1);
    if (frame !== this.#want || looped !== this.#looped) {
      if (frame !== this.#want && !this.#ready.moveTo(frame) && !this.#pending.has(frame)) this.#keepFrom = frame;
      this.#want = frame;
      this.#looped = looped;
    }
    this.#pump();
    const t = this.#ready.take(frame);
    if (!t) return null;
    if (t.frame === this.#shown) {
      t.value.close();
      return null;
    }
    this.#shown = t.frame;
    return t.value;
  }

  close(): void {
    this.#ready.clear();
    if (this.#decoder.state !== "closed") this.#decoder.close();
  }
}

/** The fallback decoder Worker's loop (self-contained; its source is av1WorkerSource()). */
function av1WorkerMain(): void {
  type Ctx = { postMessage(m: unknown, t?: Transferable[]): void; onmessage: ((e: MessageEvent) => void) | null };
  const ctx = self as unknown as Ctx;
  const g = globalThis as unknown as { av1Module: typeof av1Module; planStep: typeof planStep; AHEAD: number };
  let mod: Awaited<ReturnType<typeof av1Module>> | null = null;
  const streams = new Map<number, { frames: number; table: Uint32Array; chunkFrames: number; chunks: Map<number, Uint8Array>; keys: Uint32Array }>();
  interface P {
    stream: number;
    h: number;
    pos: number;
    keepFrom: number;
    want: number;
    looped: boolean;
    /** Seek generation stamped on every posted frame so stale in-flight frames are discarded. */
    gen: number;
    /** Frames posted to the engine Worker and not yet passed by its player, in order. */
    sent: number[];
  }
  const players = new Map<number, P>();
  let scheduled = false;
  const schedule = () => {
    if (scheduled) return;
    scheduled = true;
    setTimeout(step, 0);
  };
  // One unit per turn, so a new `want` is read between units.
  function step(): void {
    scheduled = false;
    for (const [id, p] of players) {
      const s = streams.get(p.stream);
      if (!s || !mod || p.want < 0) continue;
      const present = (f: number) => s.chunks.has(Math.floor(f / s.chunkFrames));
      const st = g.planStep(s.frames, s.keys, p.pos, (f) => p.sent.includes(f), p.sent.length, p.want, p.looped, g.AHEAD, present);
      if (st === "idle") continue;
      if (typeof st === "number") {
        if (p.pos < s.frames || st !== 0) {
          mod.flush(p.h);
          p.sent.length = 0;
          p.keepFrom = Math.min(p.want, s.frames - 1);
        } else {
          p.keepFrom = 0;
        }
        p.pos = st;
      }
      const chunk = s.chunks.get(Math.floor(p.pos / s.chunkFrames));
      if (!chunk) continue;
      const n = p.pos++;
      const o = s.table[n * 3]!;
      try {
        const pic = mod.decode(p.h, chunk.subarray(o, o + s.table[n * 3 + 1]!));
        if (pic && n >= p.keepFrom) {
          p.sent.push(n);
          ctx.postMessage(
            { type: "frame", player: id, gen: p.gen, frame: n, width: pic.width, height: pic.height, i420: pic.i420.buffer },
            [pic.i420.buffer],
          );
        }
      } catch (e) {
        ctx.postMessage({ type: "error", player: id, reason: String(e) });
        players.delete(id);
      }
      schedule();
      return;
    }
  }
  ctx.onmessage = async (e: MessageEvent) => {
    const m = e.data;
    if (m.type === "load") {
      try {
        mod = await g.av1Module(m.bytes);
        ctx.postMessage({ type: "ready" });
      } catch (err) {
        ctx.postMessage({ type: "failed", reason: `cannot load the AV1 decoder ${m.url}: ${String(err)}` });
      }
    } else if (m.type === "stream") {
      const table = new Uint32Array(m.table);
      const keys: number[] = [];
      for (let i = 0; i < table.length / 3; i++) if (table[i * 3 + 2]) keys.push(i);
      streams.set(m.stream, { frames: table.length / 3, table, chunkFrames: m.chunkFrames, chunks: new Map(), keys: Uint32Array.from(keys) });
    } else if (m.type === "chunk") {
      const s = streams.get(m.stream);
      if (s && m.data) s.chunks.set(m.n, new Uint8Array(m.data));
      else if (s) s.chunks.delete(m.n);
      schedule();
    } else if (m.type === "want") {
      let p = players.get(m.player);
      if (!p && mod) {
        p = { stream: m.stream, h: mod.open(), pos: 0, keepFrom: 0, want: -1, looped: false, gen: m.gen ?? 0, sent: [] };
        players.set(m.player, p);
      }
      if (!p) return;
      const gen = typeof m.gen === "number" ? m.gen : p.gen;
      if (gen !== p.gen) {
        p.gen = gen;
        p.sent.length = 0;
        p.keepFrom = m.frame;
      } else {
        const at = p.sent.indexOf(m.frame);
        if (at >= 0) p.sent.splice(0, at);
        else if (m.frame !== p.want) {
          p.sent.length = 0;
          p.keepFrom = m.frame;
        }
      }
      p.want = m.frame;
      p.looped = m.looped;
      schedule();
    } else if (m.type === "close") {
      const p = players.get(m.player);
      if (p && mod) mod.close(p.h);
      players.delete(m.player);
    }
  };
}

/** The fallback decoder Worker's whole source. */
export function av1WorkerSource(): string {
  return `const AHEAD = ${AHEAD};
const planStep = ${planStep.toString()};
const av1Module = ${av1Module.toString()};
globalThis.AHEAD = AHEAD; globalThis.planStep = planStep; globalThis.av1Module = av1Module;
(${av1WorkerMain.toString()})();
`;
}

/** I420 planes as a VideoFrame the browser converts (BT.709, limited range: what the cook encodes). */
function i420Frame(width: number, height: number, frame: number, i420: ArrayBuffer): VideoFrame {
  return new VideoFrame(new Uint8Array(i420), {
    format: "I420",
    codedWidth: width,
    codedHeight: height,
    timestamp: frame,
    colorSpace: { primaries: "bt709", transfer: "bt709", matrix: "bt709", fullRange: false },
  });
}

/** A player decoding with rav1d in the fallback Worker. */
export class WasmPlayer implements Player {
  readonly #ready = new Ready<{ width: number; height: number; i420: ArrayBuffer }>(() => {});
  #want = -1;
  #looped = false;
  #shown = -1;
  #gen = 0;
  #error: string | null = null;

  readonly id: number;
  readonly stream: number;
  readonly frames: number;
  readonly worker: Pick<Worker, "postMessage">;

  constructor(id: number, stream: number, frames: number, worker: Pick<Worker, "postMessage">) {
    this.id = id;
    this.stream = stream;
    this.frames = frames;
    this.worker = worker;
  }

  get generation(): number {
    return this.#gen;
  }

  fail(reason: string): void {
    this.#error = reason;
  }

  error(): string | null {
    return this.#error;
  }

  /** A frame the Worker decoded; stale frames from prior seek generations are discarded. */
  put(frame: number, value: { width: number; height: number; i420: ArrayBuffer }, gen?: number): void {
    if (gen !== undefined && gen !== this.#gen) return;
    this.#ready.items.push({ frame, value });
  }

  want(frame: number, looped: boolean): VideoFrame | null {
    frame = Math.min(frame, this.frames - 1);
    if (frame !== this.#want || looped !== this.#looped) {
      const seek = this.#want >= 0 && (frame < this.#want || frame > this.#want + AHEAD);
      if (seek && !this.#ready.moveTo(frame)) {
        this.#gen++;
        this.#shown = -1;
      }
      this.#want = frame;
      this.#looped = looped;
      this.worker.postMessage({ type: "want", player: this.id, stream: this.stream, frame, looped, gen: this.#gen });
    }
    const t = this.#ready.take(frame);
    if (!t || t.frame === this.#shown) return null;
    this.#shown = t.frame;
    return i420Frame(t.value.width, t.value.height, t.frame, t.value.i420);
  }

  close(): void {
    this.#ready.clear();
    this.worker.postMessage({ type: "close", player: this.id });
  }
}

/** Every stream and player of one engine Worker. */
export class VideoStreams {
  readonly #streams = new Map<number, StreamUnits>();
  readonly #players = new Map<number, Player>();
  readonly #errors = new Map<number, string>();
  readonly #workerStreams = new Set<number>();
  #worker: Worker | null = null;
  #workerReady: Promise<boolean> | null = null;
  /** Why streams cannot play here, once (reported in the console). */
  failure: string | null = null;

  readonly choice: VideoDecoderChoice;
  /** The fallback module's URL (dist/av1/og-cap-av1.wasm, or av1/og-cap-av1.wasm beside a built page). */
  readonly fallbackUrl: string;

  /** The fallback Worker's script (av1/av1-worker.js beside a built page); null: a `blob:` copy of `av1WorkerSource()`. */
  readonly workerUrl: string | null;

  constructor(choice: VideoDecoderChoice, fallbackUrl: string, workerUrl: string | null = null) {
    this.choice = choice;
    this.fallbackUrl = fallbackUrl;
    this.workerUrl = workerUrl;
  }

  /** A stream's index, handed over once by the runtime: AV1, or an H.264 or HEVC rendition (`codec`, `config`) WebCodecs decodes. */
  stream(key: number, width: number, height: number, fps: number, table: Uint32Array, chunkFrames: number, codec = "", config: Uint8Array = new Uint8Array(0)): boolean {
    if (codec) {
      this.#streams.set(key, streamUnits(width, height, fps, table.slice(), chunkFrames, codec, config.slice()));
      return true;
    }
    if (this.choice.name === "none") return false;
    const s = streamUnits(width, height, fps, table.slice(), chunkFrames);
    this.#streams.set(key, s);
    if (this.choice.name === "rav1d-wasm") {
      this.#ensureWorkerStream(key, s);
    }
    return true;
  }

  #ensureWorkerStream(key: number, s: StreamUnits): void {
    this.#startWorker();
    if (!this.#worker || this.#workerStreams.has(key)) return;
    this.#workerStreams.add(key);
    const sent = s.table.slice();
    this.#worker.postMessage({ type: "stream", stream: key, table: sent.buffer, chunkFrames: s.chunkFrames }, [sent.buffer]);
    // Forward any chunks already cached in the engine Worker (WebCodecs -> rav1d fallback).
    for (const [n, data] of s.chunks) {
      const copy = data.slice();
      this.#worker.postMessage({ type: "chunk", stream: key, n, data: copy.buffer }, [copy.buffer]);
    }
  }

  /** Chunk `n` of stream `key` landed (its units' bytes) or, with null, is let go. */
  chunk(key: number, n: number, data: Uint8Array | null): void {
    const s = this.#streams.get(key);
    if (!s) return;
    if (this.#workerStreams.has(key) && !s.codec) {
      const copy = data ? data.slice() : null;
      this.#worker?.postMessage({ type: "chunk", stream: key, n, data: copy?.buffer ?? null }, copy ? [copy.buffer] : []);
      if (this.choice.name === "rav1d-wasm") return;
    }
    if (data) s.chunks.set(n, data.slice());
    else s.chunks.delete(n);
  }

  #startWorker(): void {
    if (this.#workerReady) return;
    let url: string | null = null;
    try {
      if (!this.workerUrl) url = URL.createObjectURL(new Blob([av1WorkerSource()], { type: "text/javascript" }));
      const w = new Worker(this.workerUrl ?? url!);
      this.#worker = w;
      this.#workerReady = new Promise((resolve) => {
        w.onmessage = (e: MessageEvent) => {
          const m = e.data;
          if (m.type === "ready") resolve(true);
          else if (m.type === "failed") {
            this.failure = m.reason;
            console.warn(`og.video: ${m.reason}`);
            resolve(false);
          } else if (m.type === "frame") {
            const p = this.#players.get(m.player);
            if (p instanceof WasmPlayer) p.put(m.frame, { width: m.width, height: m.height, i420: m.i420 }, m.gen);
          } else if (m.type === "error") {
            const reason = String(m.reason);
            this.#errors.set(m.player, reason);
            const p = this.#players.get(m.player);
            if (p instanceof WasmPlayer) p.fail(reason);
            console.warn(`og.video: player ${m.player}: ${reason}`);
          }
        };
        // Its script refused (a CSP) or missing: streams cannot play here, and nothing waits on it.
        w.onerror = () => {
          this.failure ??= "the AV1 decoder Worker's script did not load";
          console.warn(`og.video: ${this.failure}`);
          resolve(false);
        };
        // The decoder consumes bytes fetched on the engine Worker, sharing
        // boot/lazy-asset concurrency even without cross-origin isolation.
        void fetchResource(new URL(this.fallbackUrl, location.href)).then(async (r) => {
          const bytes = await r.arrayBuffer();
          w.postMessage({ type: "load", bytes, url: this.fallbackUrl }, [bytes]);
        }).catch((e: unknown) => {
          this.failure = `this browser decodes no AV1, and the decoder that stands in for it is missing: ${e instanceof Error ? e.message : String(e)}`;
          console.warn(`og.video: ${this.failure}`);
          resolve(false);
        });
      });
    } catch (e) {
      if (url) URL.revokeObjectURL(url);
      this.failure = `cannot start the AV1 decoder Worker: ${String(e)}`;
      this.#workerReady = Promise.resolve(false);
    }
  }

  /** Closes and removes an idle player's decoder, freeing hardware slots and VideoFrames. */
  close(player: number): void {
    const p = this.#players.get(player);
    if (p) {
      p.close();
      this.#players.delete(player);
    }
    this.#errors.delete(player);
  }

  /** Returns any fatal decoder error for `stream`/`player` (or null while healthy). */
  error(_stream: number, player: number): string | null {
    if (this.failure) return this.failure;
    const p = this.#players.get(player);
    return p?.error() ?? this.#errors.get(player) ?? null;
  }

  /** The frame to show for player `player` of stream `stream`, at `frame`; null while nothing newer is decoded. */
  want(player: number, stream: number, frame: number, looped: boolean): VideoFrame | null {
    let p = this.#players.get(player);
    // If a player changed streams (e.g. ABR quality switch), close the old decoder first.
    if (p && p.stream !== stream) {
      p.close();
      this.#players.delete(player);
      this.#errors.delete(player);
      p = undefined;
    }
    // If WebCodecs failed at runtime on an AV1 stream, fall back seamlessly to rav1d-wasm.
    if (p instanceof WebCodecsPlayer && p.error()) {
      const s = this.#streams.get(stream);
      if (s && !s.codec && typeof WebAssembly === "object" && typeof VideoFrame === "function" && !this.failure) {
        console.warn(`og.video: WebCodecs AV1 failed (${p.error()}); falling back to rav1d-wasm`);
        p.close();
        this.#ensureWorkerStream(stream, s);
        if (this.#worker) {
          p = new WasmPlayer(player, stream, s.frames, this.#worker);
          this.#players.set(player, p);
          this.#errors.delete(player);
        }
      }
    }
    if (!p) {
      const s = this.#streams.get(stream);
      if (!s) return null;
      if (this.choice.name === "webcodecs" || s.codec) p = new WebCodecsPlayer(stream, s);
      else if (this.choice.name === "rav1d-wasm" && this.#worker) p = new WasmPlayer(player, stream, s.frames, this.#worker);
      else return null;
      this.#players.set(player, p);
    }
    try {
      return p.want(frame, looped);
    } catch (e) {
      const reason = e instanceof Error ? e.message : String(e);
      if (!this.#errors.has(player)) console.warn(`og.video: player ${player}: ${reason}`);
      this.#errors.set(player, reason);
      return null;
    }
  }
}
