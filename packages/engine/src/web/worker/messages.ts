// What the shell sends the engine Worker (worker.ts), and the Worker's global
// scope as it uses it.

import type { ProjectStartup } from "../../../types/index.d.ts";
import type { RoomHostEvent } from "../../../types/internal.d.ts";
import type { PlatformAnswer, PlatformNotice } from "../../platform-local.ts";
import type { AudioLatencyMessage, AudioMessage } from "../audio.ts";
import type { InjectedInput } from "../input.ts";
import type { RpcRings } from "../rpc-ring.ts";
import type { SessionGrant } from "./shared.ts";
import type { CapabilitySpec } from "../capabilities.ts";

export interface Start {
  type: "start";
  glue: string;
  wasm: string;
  /**
   * The lanes variant (the atomics build, its own glue and module) and the
   * Worker pool's threads, when the shell chose lanes (laneChoice in
   * shell.ts); without it, or when it fails to start, `glue`/`wasm` run
   * single-threaded.
   */
  lanes?: { glue: string; wasm: string; threads: number; bytes?: number };
  /** Why the shell did not choose lanes, reported back in ready. */
  lanesWhy?: string;
  /**
   * Explicit async capability sidecars (`og-cap-*.wasm`) declared in
   * `manifest.json` / `og-config`, preloaded concurrently during 4-track
   * Parallel DAG Web Boot before tick 0.
   */
  capabilities?: CapabilitySpec;
  canvas?: OffscreenCanvas;
  bitmapPresentation?: boolean;
  /** A headless WebGPU texture target instead of a transferred canvas. */
  offscreen?: { width: number; height: number };
  seed?: number;
  /** Replay clock at tick zero in UTC milliseconds. Omit for the browser clock. */
  clock?: number;
  ring?: SharedArrayBuffer;
  /** The page and engine/lane Workers' shared download budget, when isolated. */
  network?: SharedArrayBuffer;
  rpc?: RpcRings;
  autoplay?: boolean;
  /** The page draws the loading screen (project.ts `loading page`, fork s61): the canvas covered until og.loading.done. */
  stages?: boolean;
  /**
   * project.ts `publish { pipelines }`, absent for `auto` (worker/device.ts `choose`):
   * `sync` creates immediately, `async` queues batches, `prewarm` batches only behind the gate.
   */
  pipelines?: "sync" | "async" | "prewarm";
  /** The URL base whose `cooked/` bundle the engine opens (`.` next to the page). */
  root?: string;
  /** `<root>/cooked/bundle.ogb`'s integrity: a package from an asset base, every file checked (shell.ts `rootIntegrity`). */
  rootIntegrity?: string;
  /** The content base og.load.data reads catalogs from (shell.ts `content`). */
  content?: string;
  /** The page names the content base later (a `content` message, once its Player answered). */
  contentLater?: boolean;
  /** The page names what carries the rooms later (a `room-host` message). */
  roomsLater?: boolean;
  /** The Basis transcoder's script and module. */
  basis?: { js: string; wasm: string };
  /** The rav1d fallback decoder's module URL (dist/av1/og-cap-av1.wasm by default). */
  av1?: string;
  /**
   * The decoder Workers' scripts on the page's origin (a built page's audio-decoder.js and
   * av1/av1-worker.js), so a CSP without `worker-src blob:` serves them; each one absent starts
   * from a `blob:` copy of its source.
   */
  decoders?: { audio?: string; av1?: string };
  /** Checked normalized startup data (CreateOptions.project). */
  project?: ProjectStartup;
  /** The locale og.i18n is asked for (the page's `navigator.language`). */
  locale?: string;
  /** The play surface in CSS pixels, its DPR and safe area: what the UI lays out in. */
  viewport?: Viewport;
  /** Bytes the boot will fetch (the wasm, the cooked bundle), for real progress; omitted: counted as they arrive. */
  expect?: { wasm?: number; cooked?: number };
  /**
   * Without autoplay: take the first tick before the first frame, so the frame behind a play gate shows the
   * game's first screen (its UI is built by ticks), then the ticks that apply the platform's answers to it (settle.ts).
   */
  prime?: boolean;
  /** Record the run's trace from the boot on (src/trace.ts; the shell's `trace()` reads it). */
  trace?: boolean;
  /** Record the played frames for field telemetry (the engine's performance record; the `telemetry` call takes them binned). */
  telemetry?: boolean;
  /** Ask for the low-power GPU adapter: the player's power preference from the last load (og.render.setDisplay). */
  lowPower?: boolean;
  /**
   * The page's `(dynamic-range: high)`: the Worker has no matchMedia, and without it the renderer takes an SDR
   * display for HDR and its sky clips white. Omitted where the page cannot ask either.
   */
  highDynamicRange?: boolean;
  /** A harness's: the renderer made for its compatibility tier on any adapter (ShellOptions `renderTier`). */
  renderTier?: "compat";
}

export type Viewport = { width: number; height: number; dpr: number; safeArea?: Record<string, number>; smallWidth?: number; smallHeight?: number; largeWidth?: number; largeHeight?: number; covered?: Record<string, number>; coarsePointer?: boolean; reducedMotion?: boolean; highContrast?: boolean };

interface Call {
  type: "call";
  id: number;
  method: string;
  args: unknown[];
}

export type Message =
  | Start
  | Call
  | { type: "stop" }
  | { type: "input"; event: InjectedInput }
  | { type: "play"; on: boolean }
  | { type: "rpc"; frame: string }
  | { type: "viewport"; viewport: Viewport }
  | { type: "resize"; width: number; height: number; viewport: Viewport }
  | { type: "platform-answer"; request: number; answer: PlatformAnswer }
  | { type: "platform-notice"; notice: PlatformNotice }
  | { type: "platform-host"; host: string; capabilities: string[]; time?: number; poll?: boolean }
  | { type: "server-answer"; request: number; answer: import("../../server-host.ts").ServerAnswer }
  | { type: "server-notice"; notice: import("../../server-host.ts").ServerNoticePayload }
  | { type: "server-host"; host: string; connected: boolean; player: string; name: string; poll?: boolean }
  | { type: "room-events"; events: RoomHostEvent[] }
  /** og.load.data's content base, named once the page's platform settled (Shell.setContent); empty: none. */
  | { type: "content"; base: string }
  | { type: "room-host"; host: string; join?: string }
  /** og.shared: the page's session provider's name, and its answer to the Worker's `shared` ask number `request`. */
  | { type: "shared-host"; host: string }
  | { type: "shared-session"; request: number; grant: SessionGrant }
  | { type: "fullscreen"; on: boolean }
  /** The display's refresh as the page measured it (shell/display.ts), Hz: og_present_refresh. */
  | { type: "refresh"; hz: number }
  /** The page's `(dynamic-range: high)` changed: as `Start.highDynamicRange`. */
  | { type: "dynamic-range"; high: boolean }
  /** The page's display frame a Worker without requestAnimationFrame asked for (its `vsync`): its time on the shared timeline (performance.timeOrigin + the frame's timestamp). */
  | { type: "vsync"; time: number }
  | { type: "bitmap-consumed" }
  /** The canvas the page put over the lost one (the Worker's `canvas-lost`). */
  | { type: "canvas"; canvas: OffscreenCanvas }
  | { type: "mouse-report"; active: boolean; unsupported: boolean }
  | { type: "keyboard-layout"; labels: { code: string; label: string }[] }
  | AudioMessage
  | AudioLatencyMessage;

export interface WorkerScope {
  onmessage: ((e: { data: Message }) => void | Promise<unknown>) | null;
  addEventListener?(type: string, fn: (e: { message?: string; error?: unknown; reason?: unknown; preventDefault?(): void }) => void): void;
  postMessage(message: unknown, transfer?: Transferable[]): void;
  requestAnimationFrame?(fn: (t: number) => void): number;
  /** A page's Worker's script URL; absent in bun's Worker, which hosts this module in the tests. */
  readonly location?: { readonly href: string; readonly pathname: string };
}
