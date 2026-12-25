// The native host loader: the napi addon (origin-engine.node, built from
// crates/og-host-node) under bun or node, headless. `loadGame` imports a game
// bundle and assembles its engine; `og run --headless` drives it (run.ts).

import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { addonPath, loadAddon } from "./addon.ts";
export { addonPath };
import {
  ARRAYS,
  bindHost,
  boundHost,
  type ColumnArray,
  createEngine,
  type CreateOptions,
  type Engine,
  type GameToken,
  type HostBinding,
  type Result,
} from "../runtime.ts";
import { decodeWire } from "../runtime/wire.ts";
import type { GameRevision, AppliedRevision } from "./revision.ts";
export type { GameRevision, AppliedRevision };

/** The addon's own symbols beyond the shared ABI. */
export interface NativeExtras {
  og_node_views_mode(): string;
  /** Retain the device and compatible pipelines between sequential fresh runs. */
  og_node_resident(enabled: boolean): void;
  og_node_attach_offscreen(engine: number, width: number, height: number): Uint8Array;
  /** Waits for the offscreen renderer's GPU work (frame-time benches). */
  og_node_wait_gpu(engine: number): Uint8Array;
  /** A budget run gets the adapter exclusively; functional runs may overlap. */
  og_node_playtest_gpu(path: string, exclusive: boolean): { release(): void } | null;
  /** Runs a local room frame with exclusive use of the peers' GPU. */
  og_node_room_frame<T>(engine: number, path: string, frame: () => T): T;
  /**
   * The kind of frame the host steps (og-runtime's FrameKind): "scripted" for `og run` without --realtime (drawn at the
   * configured quality, no sample of automatic quality, never waiting), "recorded" for `og render` (every frame is
   * written out, so each settles the work due by its tick, as a capture does), "display" otherwise.
   */
  og_node_frame_kind(engine: number, kind: "display" | "scripted" | "recorded"): void;
  og_node_capture_only(engine: number, on: boolean): void;
  og_node_probe_listen(engine: number, port: number): Uint8Array;
  og_node_probe_serve(engine: number): number;
  og_node_probe_close(engine: number): boolean;
  /** Connect an engine's rooms to `og relay` (`ws://host:port/<room>` joins that room). A Result. */
  og_node_room_connect(engine: number, url: string): Uint8Array;
  /** Carry room ops to the relay and its events to the engine; the events delivered. */
  og_node_room_pump(engine: number): number;
  og_node_room_close(engine: number): boolean;
  /** Give an engine a static session provider (`og run --shared`), including WebTransport certificate hashes. Returns an OGWire Result with a reason for invalid endpoints or hashes. */
  og_node_shared_attach(engine: number, url: string, token: string, certHash: string): Uint8Array;
  /** Carry the engine's shared-world ops to its connection and what it says back; the events delivered. */
  og_node_shared_pump(engine: number): number;
  /** Start a relay in this process on 127.0.0.1 (0 a free port) for as long as it lives. A Result with the port. */
  og_node_relay_start(port: number): Uint8Array;
  /** Last drawn frame and actual size as OGWire Result<NativeRenderFrame>; refused without a frame. Development only. */
  og_node_render_frame(engine: number): Uint8Array;
  /** Waits for every pipeline compile the process started (the full lit variants included), so the display frames after it repeat byte for byte. Development only. */
  og_node_settle_pipelines(): void;
  /** `og replay`: OGWire optional type/field table (null discovers the world's own), answering Result<NativeReplayHash>. Not in publish builds. */
  og_node_replay_hash(engine: number, table: Uint8Array): Uint8Array;
  /** `og replay compare`: recorded save against the world now, as OGWire Result<NativeReplayDiff>. Not in publish builds. */
  og_node_replay_diff(engine: number, saveText: string): Uint8Array;
  /** `og run --restart-at`: OGWire ignore table and kept-field list, answering Result<NativeRestartDiff>. Not in publish builds. */
  og_node_restart_diff(engine: number, saveText: string, ignore: Uint8Array, keep: Uint8Array): Uint8Array;
  /** `og inspect ui`: last laid-out frame and accessibility tree, as OGWire Result<NativeUiFrame>. Not in publish builds. */
  og_node_ui_frame(engine: number): Uint8Array;
  /** `og dev`: in-place asset/UI refresh as an OGWire Result<HostDevRefresh>. Not in publish builds. */
  og_node_dev_refresh?(engine: number): Uint8Array;
}

let extras: NativeExtras | null = null;
const arrays = new WeakMap<ArrayBuffer, ColumnArray>();

/** Load the addon and bind the runtime to it (once per process). */
export function loadNativeHost(path: string = addonPath()): HostBinding {
  const bound = boundHost();
  if (bound) return bound;
  const addon = loadAddon(path);
  extras = addon;
  process.on("exit", () => addon.og_node_resident?.(false));
  // An ArrayBuffer the addon made and keeps: it never moves.
  const shared = { buffer: addon.og_host_shared() as ArrayBuffer, offset: 0 };
  const binding: HostBinding = {
    abi: addon,
    name: "node",
    shared: () => shared,
    columns(raw, kinds, _count) {
      if (!Array.isArray(raw) || raw.length === 0) return null;
      // The host hands out the same buffer while a column stays put: so does this.
      return (raw as ArrayBuffer[]).map((buffer, i) => {
        const kind = kinds[i]!.array;
        const known = arrays.get(buffer);
        if (known && known.constructor.name === kind && known.byteLength === buffer.byteLength) return known;
        const made = new ARRAYS[kind](buffer);
        arrays.set(buffer, made);
        return made;
      });
    },
  };
  bindHost(binding);
  return binding;
}

/** The addon's extras (view mode, offscreen renderer), once loaded. */
export function native(): NativeExtras {
  if (!extras) loadNativeHost();
  return extras!;
}

/**
 * Attaches the headless renderer a native run draws with and answers its
 * tier. An unavailable adapter leaves simulation running with unchecked
 * frames; other initialization errors still fail.
 */
export function attachRenderer(
  engine: number,
  width: number,
  height: number,
  attach: (engine: number, width: number, height: number) => Uint8Array = (e, w, h) => native().og_node_attach_offscreen(e, w, h),
): { ok: true; value: string; adapterError: string | null } | { ok: false; reason: string } {
  const attached = decodeWire<Result<string>>(attach(engine, width, height));
  if (attached.ok) return { ok: true, value: attached.value!, adapterError: null };
  const reason = attached.reason ?? "no renderer";
  if (!reason.startsWith("no GPU adapter:")) return { ok: false, reason };
  const expected = ["none", "off"].includes(process.env.OG_RENDERER?.trim().toLowerCase() ?? "");
  process.stderr.write(`WARNING ${expected ? "" : "unexpected "}missing GPU: ${reason}; GPU checks are skipped/unchecked, not passed\n`);
  return { ok: true, value: "none", adapterError: reason };
}

/** Import a game bundle (its default export is `og.game(...)`) and assemble its engine (`options.root`: the project whose cooked/ it opens). */
export async function loadGame(entry: string, options: CreateOptions = {}): Promise<Result<Engine>> {
  loadNativeHost();
  const mod = (await import(pathToFileURL(resolve(entry)).href)) as { default?: GameToken };
  if (!mod.default) return { ok: false, reason: `${entry} has no default export: export default og.game({ ... })` };
  const created = createEngine(mod.default, options);
  if (created.ok && !options.deferStart) {
    const prepared = await created.value.prepare();
    if (!prepared.ok) {
      created.value.destroy();
      return prepared;
    }
  }
  return created;
}

/**
 * Apply one prepared revision to an existing native game between frames.
 * Wait for this promise before stepping the world. Cook edited assets first.
 * For code, load a freshly bundled module (a unique file per build on Bun)
 * so its declarations run. "ui" is for edits confined to UI components.
 * Set preserveFields to reject any data loss during schema migration.
 * Check report.warnings on success: incompatible resources may have stayed
 * on the last working version. This never creates a renderer or runs start.
 */
export async function reloadGame(engine: Engine, change: GameRevision): Promise<Result<AppliedRevision>> {
  const { apply } = await import("./revision.ts");
  return apply(engine, native(), change);
}

export { createEngine };
export type { Engine, Result };
