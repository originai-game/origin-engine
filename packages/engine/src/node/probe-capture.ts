// Shared L1 og-probe offscreen capture core (used by gallery.ts and ui-run.ts,
// matching render.ts): simulates ticks under `og_node_capture_only(true)` with
// zero GPU renders, draws ONLY the target/settled frame, and reads back raw
// RGBA8 bytes via `og_node_render_frame` (no PNG encode, no Base64, no disk I/O).

import type { Engine, Result } from "../runtime.ts";
import { decodeWire } from "../runtime/wire.ts";
import type { NativeRenderFrame } from "../../types/internal.d.ts";
import type { Image } from "./png.ts";

export interface ProbeExtras {
  og_node_capture_only(engine: number, on: boolean): void;
  og_node_frame_kind(engine: number, kind: "display" | "scripted" | "recorded"): void;
  og_node_render_frame(engine: number): Uint8Array;
}

export interface SimulateOptions {
  signal?: AbortSignal | undefined;
  onTick?: ((tick: number) => void) | undefined;
}

/** Advance `ticks` fixed simulation steps with GPU rendering disabled (`capture_only = true`). */
export async function simulateTicks(
  engine: Engine,
  extras: ProbeExtras,
  ticks: number,
  opts: SimulateOptions = {},
): Promise<{ ticksRun: number; quit: boolean; failed?: string | undefined }> {
  if (ticks <= 0) return { ticksRun: 0, quit: false };
  const tickMs = 1000 / engine.rate;
  extras.og_node_capture_only(engine.id, true);
  let ticksRun = 0;
  for (let i = 0; i < ticks; i++) {
    if (opts.signal && i > 0 && i % 16 === 0) {
      await new Promise<void>((r) => setTimeout(r, 0));
      if (opts.signal.aborted) return { ticksRun, quit: true };
    }
    const a = engine.frame(tickMs);
    if (!a.ok) return { ticksRun, quit: true, failed: a.reason ?? "the frame failed" };
    ticksRun += a.ticks ?? 1;
    opts.onTick?.(a.tick ?? 0);
    if (a.quit) return { ticksRun, quit: true };
  }
  return { ticksRun, quit: false };
}

export interface UiDumpSnapshot {
  moving?: boolean;
  overlaps?: unknown[];
  warnings?: unknown[];
  elements?: Array<{
    id?: string;
    parent?: string;
    class?: string;
    name?: string;
    text?: string;
    role?: string;
    x?: number;
    y?: number;
    width?: number;
    height?: number;
    disabled?: boolean;
    ink?: number[];
    halo?: number[];
    fontSize?: number;
    textLines?: number[][];
    textTransform?: number[];
    clip?: number[];
    brokenWords?: string[];
  }>;
}

/**
 * Simulate under `capture_only = true` until `dump_ui.moving !== true` (finite
 * entrances/transitions settle; infinite loops never set `moving`), or until
 * `maxTicks` is reached. Zero GPU frames are rendered while settling.
 */
export async function simulateUntilSettled(
  engine: Engine,
  extras: ProbeExtras,
  opts: {
    minTicks?: number | undefined;
    maxTicks?: number | undefined;
    checkEvery?: number | undefined;
    signal?: AbortSignal | undefined;
  } = {},
): Promise<{ ticksRun: number; dump: UiDumpSnapshot; quit: boolean; failed?: string | undefined }> {
  const minTicks = opts.minTicks ?? 4;
  const maxTicks = opts.maxTicks ?? 150;
  const checkEvery = Math.max(1, opts.checkEvery ?? 2);
  let total = 0;
  const first = await simulateTicks(engine, extras, minTicks, { signal: opts.signal });
  total += first.ticksRun;
  if (first.quit || first.failed) {
    return { ticksRun: total, dump: (engine.probe.dump({ what: "ui" }) as UiDumpSnapshot) ?? {}, quit: first.quit, failed: first.failed };
  }
  let dump = (engine.probe.dump({ what: "ui" }) as UiDumpSnapshot) ?? {};
  while (dump.moving === true && total < maxTicks) {
    const step = Math.min(checkEvery, maxTicks - total);
    const next = await simulateTicks(engine, extras, step, { signal: opts.signal });
    total += next.ticksRun;
    if (next.quit || next.failed) {
      dump = (engine.probe.dump({ what: "ui" }) as UiDumpSnapshot) ?? {};
      return { ticksRun: total, dump, quit: next.quit, failed: next.failed };
    }
    dump = (engine.probe.dump({ what: "ui" }) as UiDumpSnapshot) ?? {};
  }
  return { ticksRun: total, dump, quit: false };
}

/**
 * Render exactly ONE GPU frame (optionally stepping 1 tick) and read back raw
 * RGBA8 bytes via `og_node_render_frame` (L1 probe capture: zero PNG encode,
 * zero Base64, zero disk I/O). Re-enables `capture_only` before returning.
 */
export function captureRawFrame(
  engine: Engine,
  extras: ProbeExtras,
  stepTick = false,
): { ok: true; image: Image; quit: boolean } | { ok: false; reason: string } {
  const dt = stepTick ? 1000 / engine.rate : 0;
  extras.og_node_capture_only(engine.id, false);
  try {
    const answer = engine.frame(dt);
    if (!answer.ok) return { ok: false, reason: answer.reason ?? "the frame failed" };
    if (!answer.rendered) return { ok: false, reason: "the frame was not drawn" };
    const frame = decodeWire<Result<NativeRenderFrame>>(extras.og_node_render_frame(engine.id));
    if (!frame.ok) return { ok: false, reason: frame.reason };
    const { width, height, rgba } = frame.value;
    if (rgba.length !== width * height * 4) {
      return { ok: false, reason: `read back ${rgba.length} bytes, expected ${width}x${height} RGBA` };
    }
    // Copy out of the native buffer slice so subsequent GPU readbacks cannot alias it.
    return { ok: true, image: { width, height, rgba: new Uint8Array(rgba) }, quit: answer.quit ?? false };
  } finally {
    extras.og_node_capture_only(engine.id, true);
  }
}

/** Precomputed WCAG 2.x linear channel luminance LUT for sRGB 0..255. */
const SRGB_LIN = (() => {
  const lut = new Float64Array(256);
  for (let i = 0; i < 256; i++) {
    const v = i / 255;
    lut[i] = v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  }
  return lut;
})();

function lumByte(r: number, g: number, b: number): number {
  return 0.2126 * SRGB_LIN[r & 255]! + 0.7152 * SRGB_LIN[g & 255]! + 0.0722 * SRGB_LIN[b & 255]!;
}

function lumFloat(r: number, g: number, b: number): number {
  const c = (v: number) => {
    const s = Math.max(0, Math.min(255, v)) / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * c(r) + 0.7152 * c(g) + 0.0722 * c(b);
}

/** WCAG 2 contrast ratio of two sRGB colours (0-255). */
export function contrast(a: readonly number[], b: readonly number[]): number {
  const x = lumFloat(a[0]!, a[1]!, a[2]!);
  const y = lumFloat(b[0]!, b[1]!, b[2]!);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

interface TextElement {
  id?: string;
  parent?: string;
  class?: string;
  text?: string;
  disabled?: boolean;
  ink?: number[];
  halo?: number[];
  fontSize?: number;
  textLines?: number[][];
  textTransform?: number[];
  clip?: number[];
}

// Reusable scratch buffers for zero-GC-pressure contrast scanning.
let scratchDist = new Float32Array(4096);
let scratchOff = new Int32Array(4096);
let scratchIdx = new Int32Array(4096);

function ensureScratch(cap: number): void {
  if (cap <= scratchDist.length) return;
  let next = scratchDist.length;
  while (next < cap) next *= 2;
  scratchDist = new Float32Array(next);
  scratchOff = new Int32Array(next);
  scratchIdx = new Int32Array(next);
}

/**
 * Fast TypedArray implementation of WCAG AA text contrast inspection over a raw
 * RGBA8 frame (identical math and rules to the original gallery lowContrast).
 */
export function lowContrast(
  dump: { elements?: TextElement[] },
  frame: Image,
  scale: number,
  caption?: string,
): string[] {
  const els = dump.elements ?? [];
  const byId = new Map<string, TextElement>();
  for (const e of els) byId.set(e.id ?? "", e);
  const disabled = (e: TextElement | undefined): boolean => {
    for (let cur = e, depth = 0; cur && depth < 64; cur = cur.parent ? byId.get(cur.parent) : undefined, depth++) {
      if (cur.disabled === true) return true;
    }
    return false;
  };
  const scrollMask = (e: TextElement | undefined): { x: boolean; y: boolean } => {
    let x = false, y = false;
    for (let cur = e, depth = 0; cur && depth < 64; cur = cur.parent ? byId.get(cur.parent) : undefined, depth++) {
      const cls = cur.class ?? "";
      if (cls.includes("mask-scroll-x")) x = true;
      if (cls.includes("mask-scroll-y")) y = true;
    }
    return { x, y };
  };

  const out: string[] = [];
  const rgba = frame.rgba;
  const fw = frame.width;
  const fh = frame.height;

  for (const e of els) {
    const ink = e.ink;
    const lines = e.textLines;
    if (!ink || !lines?.length || ink[3]! < 0.05 || disabled(e) || (caption !== undefined && e.text === caption)) continue;
    const bar = (e.fontSize ?? 0) > 24 ? 3 : 4.5;
    const ir = ink[0]!, ig = ink[1]!, ib = ink[2]!, ia = ink[3]!, invA = 1 - ia;

    const halo = e.halo;
    let haloPasses = false;
    let haloR = 0, haloG = 0, haloB = 0;
    if (halo && halo[3]! >= 0.5 && halo[4]! >= 1.5) {
      const ha = halo[3]!;
      haloR = halo[0]! * ha + (1 - ha) * 128;
      haloG = halo[1]! * ha + (1 - ha) * 128;
      haloB = halo[2]! * ha + (1 - ha) * 128;
      const dr = ir * ia + haloR * invA;
      const dg = ig * ia + haloG * invA;
      const db = ib * ia + haloB * invA;
      const l1 = lumFloat(dr, dg, db);
      const l2 = lumFloat(haloR, haloG, haloB);
      haloPasses = (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05) >= bar;
    }

    const fade = scrollMask(e);
    const ratios: number[] = [];
    let gr = 0, gg = 0, gb = 0;
    let sawInkPixel = false;
    let sawHaloPixel = false;
    const tf = e.textTransform;
    const a = tf ? tf[0]! : 1, b = tf ? tf[1]! : 0, c = tf ? tf[2]! : 0, d = tf ? tf[3]! : 1, tx = tf ? tf[4]! : 0, ty = tf ? tf[5]! : 0;
    const det = a * d - b * c;
    const identity = a === 1 && b === 0 && c === 0 && d === 1 && tx === 0 && ty === 0;
    const clip = e.clip;
    const cx = clip ? clip[0]! : 0, cy = clip ? clip[1]! : 0, cw = clip ? clip[2]! : Infinity, ch = clip ? clip[3]! : Infinity;

    for (const line of lines) {
      if (Math.abs(det) < 1e-6) break;
      const bx = line[0]!, by = line[1]!, bw = line[2]!, bh = line[3]!;
      const pad = bh * 0.2;
      const lx = bx - pad, ly = by - pad, lw = bw + 2 * pad, lh = bh + 2 * pad;

      let gx0: number, gx1: number, gy0: number, gy1: number;
      let cx0: number, cx1: number, cy0: number, cy1: number;
      if (identity) {
        gx0 = bx; gx1 = bx + bw; gy0 = by; gy1 = by + bh;
        cx0 = lx; cx1 = lx + lw; cy0 = ly; cy1 = ly + lh;
      } else {
        const g0x = a * bx + c * by + tx, g0y = b * bx + d * by + ty;
        const g1x = a * (bx + bw) + c * by + tx, g1y = b * (bx + bw) + d * by + ty;
        const g2x = a * bx + c * (by + bh) + tx, g2y = b * bx + d * (by + bh) + ty;
        const g3x = a * (bx + bw) + c * (by + bh) + tx, g3y = b * (bx + bw) + d * (by + bh) + ty;
        gx0 = Math.min(g0x, g1x, g2x, g3x); gx1 = Math.max(g0x, g1x, g2x, g3x);
        gy0 = Math.min(g0y, g1y, g2y, g3y); gy1 = Math.max(g0y, g1y, g2y, g3y);
        const l0x = a * lx + c * ly + tx, l0y = b * lx + d * ly + ty;
        const l1x = a * (lx + lw) + c * ly + tx, l1y = b * (lx + lw) + d * ly + ty;
        const l2x = a * lx + c * (ly + lh) + tx, l2y = b * lx + d * (ly + lh) + ty;
        const l3x = a * (lx + lw) + c * (ly + lh) + tx, l3y = b * (lx + lw) + d * (ly + lh) + ty;
        cx0 = Math.min(l0x, l1x, l2x, l3x); cx1 = Math.max(l0x, l1x, l2x, l3x);
        cy0 = Math.min(l0y, l1y, l2y, l3y); cy1 = Math.max(l0y, l1y, l2y, l3y);
      }

      if (gx1 <= cx || gx0 >= cx + cw || gy1 <= cy || gy0 >= cy + ch) continue;
      if (fade.x && cw < Infinity && gx1 >= cx + cw - Math.min(48, cw * 0.15)) continue;
      if (fade.y && ch < Infinity && gy1 >= cy + ch - Math.min(48, ch * 0.15)) continue;

      const x0 = Math.max(0, Math.floor(Math.max(cx, cx0) * scale));
      const y0 = Math.max(0, Math.floor(Math.max(cy, cy0) * scale));
      const x1 = Math.min(fw, Math.ceil(Math.min(cx + cw, cx1) * scale));
      const y1 = Math.min(fh, Math.ceil(Math.min(cy + ch, cy1) * scale));
      const maxPx = (x1 - x0) * (y1 - y0);
      if (maxPx < 4) continue;
      ensureScratch(maxPx);

      let n = 0;
      const invScale = 1 / scale;
      if (identity) {
        for (let y = y0; y < y1; y++) {
          const v = (y + 0.5) * invScale;
          if (v < ly || v > ly + lh) continue;
          const row = y * fw;
          for (let x = x0; x < x1; x++) {
            const u = (x + 0.5) * invScale;
            if (u < lx || u > lx + lw) continue;
            const o = (row + x) * 4;
            const dr = rgba[o]! - ir, dg = rgba[o + 1]! - ig, db = rgba[o + 2]! - ib;
            scratchDist[n] = dr * dr + dg * dg + db * db;
            scratchOff[n] = o;
            scratchIdx[n] = n;
            n++;
          }
        }
      } else {
        const invDet = 1 / det;
        for (let y = y0; y < y1; y++) {
          const sy = (y + 0.5) * invScale - ty;
          const row = y * fw;
          for (let x = x0; x < x1; x++) {
            const sx = (x + 0.5) * invScale - tx;
            const u = (d * sx - c * sy) * invDet;
            const v = (a * sy - b * sx) * invDet;
            if (u < lx || u > lx + lw || v < ly || v > ly + lh) continue;
            const o = (row + x) * 4;
            const dr = rgba[o]! - ir, dg = rgba[o + 1]! - ig, db = rgba[o + 2]! - ib;
            scratchDist[n] = dr * dr + dg * dg + db * db;
            scratchOff[n] = o;
            scratchIdx[n] = n;
            n++;
          }
        }
      }

      if (n < 4) continue;
      const order = scratchIdx.subarray(0, n);
      order.sort((i, j) => scratchDist[j]! - scratchDist[i]!);
      const keep = Math.ceil(n * 0.4);
      const opaqueInk = ia >= 0.999;
      const inkLum = opaqueInk ? lumFloat(ir, ig, ib) : 0;
      for (let k = 0; k < n; k++) {
        const o = scratchOff[k]!;
        const r = rgba[o]!, g = rgba[o + 1]!, bl = rgba[o + 2]!;
        if (scratchDist[k]! <= 40 * 40 * 3) sawInkPixel = true;
        if (haloPasses) {
          const hr = r - haloR, hg = g - haloG, hb = bl - haloB;
          if (hr * hr + hg * hg + hb * hb <= 48 * 48 * 3) sawHaloPixel = true;
        }
      }
      for (let k = 0; k < keep; k++) {
        const o = scratchOff[order[k]!]!;
        const r = rgba[o]!, g = rgba[o + 1]!, bl = rgba[o + 2]!;
        const gl = lumByte(r, g, bl);
        const dl = opaqueInk ? inkLum : lumFloat(ir * ia + r * invA, ig * ia + g * invA, ib * ia + bl * invA);
        ratios.push((Math.max(dl, gl) + 0.05) / (Math.min(dl, gl) + 0.05));
      }
      const rep = scratchOff[order[Math.floor(n * 0.2)]!]!;
      gr = rgba[rep]!;
      gg = rgba[rep + 1]!;
      gb = rgba[rep + 2]!;
    }

    if (!ratios.length) continue;
    if (haloPasses && sawInkPixel && sawHaloPixel) continue;
    ratios.sort((x, y) => x - y);
    const read = ratios[Math.floor(ratios.length * 0.2)]!;
    if (read < bar) {
      const hex = (r: number, g: number, b: number) =>
        "#" + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");
      out.push(`"${(e.text ?? "").slice(0, 40)}" ${hex(ir, ig, ib)} on ${hex(gr, gg, gb)} ${read.toFixed(2)}:1 (under ${bar}:1)`);
    }
  }
  return out;
}
