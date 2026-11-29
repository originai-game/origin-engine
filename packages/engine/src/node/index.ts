// The native host loader: the napi addon (origin-engine.node, built from
// crates/og-host-node) under bun or node, headless. `loadGame` imports a game
// bundle and assembles its engine; `og run --headless` drives it (run.ts).

import { createRequire } from "node:module";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { dirname, join, resolve } from "node:path";
import { addonPath } from "./addon.ts";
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
import type { HostAbi } from "../generated/abi.ts";
import { decodeWire } from "../runtime/wire.ts";

/** The addon's own symbols beyond the shared ABI. */
export interface NativeExtras {
  og_node_views_mode(): string;
  /** The host's cooked-format stamp (og-bundle's format_stamp, 016x); absent in a host built before it existed. */
  og_node_formats?(): string;
  /** Retain the device and compatible pipelines between sequential fresh runs. */
  og_node_resident(enabled: boolean): void;
  /** Redirect reads only; source-edit commands still write to the project. */
  og_node_input_root(root: string | null, frozen: string | null): void;
  og_node_attach_offscreen(engine: number, width: number, height: number): Uint8Array;
  /** Waits for the offscreen renderer's GPU work (frame-time benches). */
  og_node_wait_gpu(engine: number): Uint8Array;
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
  /** `og ui check`: last laid-out frame and accessibility tree, as OGWire Result<NativeUiFrame>. Not in publish builds. */
  og_node_ui_frame(engine: number): Uint8Array;
  /** `og dev`: in-place asset/UI refresh as an OGWire Result<HostDevRefresh>. Not in publish builds. */
  og_node_dev_refresh?(engine: number): Uint8Array;
}

/**
 * Why the host library at `path` cannot read what the og that launched it
 * cooks, or null when it can: `cook` is that og's cooked-format stamp
 * (OG_COOK_FORMATS, which og sets; unset outside og), `host` the library's
 * (`og_node_formats`, undefined in a library older than it). Two stamps
 * differ exactly when og and the library were built from different sources,
 * one rebuilt and the other not; every loader would then refuse the blobs
 * ("holds type ...") and no re-cook could help. The message
 * names the command that rebuilds them together.
 */
export function formatsMismatch(path: string, cook: string | undefined, host: string | undefined): string | null {
  if (!cook || host === cook) return null;
  const packageRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
  const checkout = resolve(packageRoot, "..", "..");
  const local = resolve(path).startsWith(join(packageRoot, "native")) && existsSync(join(checkout, "Cargo.toml"));
  let fix: string;
  if (process.env.OG_NATIVE_ADDON) {
    fix = `point OG_NATIVE_ADDON at the host library built with this og, or unset it`;
  } else if (local) {
    let profile = "release";
    try {
      profile = readFileSync(join(packageRoot, "native", "build-profile"), "utf8").trim() || profile;
    } catch {}
    const command = profile === "dev" ? "OG_GATE=1 sh packages/engine/scripts/build.sh --native" : "OG_RELEASE=1 sh packages/engine/scripts/build.sh --native";
    fix = `rebuild og and the host library together from the checkout: \`${command}\` in ${checkout} (rebuilding og alone, such as cargo build -p og-cli, leaves the host behind)`;
  } else {
    fix = `og and this engine package are from different installs; reinstall the engine (curl -fsSL https://origingame.ai/downloads/engine/install.sh | sh) and run the og it installs`;
  }
  const hostStamp = host ?? "none (a library older than the format stamp)";
  return `the native host library ${path} was built from other engine sources than this og: og cooks formats ${cook}, the library reads ${hostStamp}, so it would refuse every blob og cooks and re-cooking cannot help. Fix: ${fix}`;
}

let extras: NativeExtras | null = null;
const arrays = new WeakMap<ArrayBuffer, ColumnArray>();

/** Load the addon and bind the runtime to it (once per process). */
export function loadNativeHost(path: string = addonPath()): HostBinding {
  const bound = boundHost();
  if (bound) return bound;
  if (!existsSync(path)) {
    throw new Error(`no native addon at ${path}: build it with \`bun run build\` in packages/engine (scripts/build.sh), or point OG_NATIVE_ADDON at one`);
  }
  const addon = createRequire(import.meta.url)(path) as HostAbi<unknown> & NativeExtras;
  const mismatch = formatsMismatch(path, process.env.OG_COOK_FORMATS, addon.og_node_formats?.());
  if (mismatch) throw new Error(mismatch);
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
  const expected = process.env.OG_RENDERER?.trim().toLowerCase() === "none";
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

export { createEngine };
export type { Engine, Result };
