// og.nav.gridFromBoxes and og.nav.slideBox (IDL `nav`, host false): a walled
// rectangle with boxes in it, as a grid agents plan on, and a square box
// moved across it without entering the boxes. Each box is a centre and half
// its size; every comparison is the same + - and abs, so every host answers
// alike.

import type { Navigation, World } from "@origingame/engine";
import { calls } from "./runtime.ts";

type W = { readonly id: number };
type V2 = { x: number; y: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason: string };

interface NavRect {
  readonly center: V2;
  readonly halfSize: V2;
}

interface BoxGridDesc {
  readonly width?: number;
  readonly height?: number;
  readonly cellSize?: number;
  readonly origin?: V2;
  readonly border?: number;
  readonly boxes?: readonly NavRect[];
  readonly pad?: number;
}

interface SlideBoxDesc {
  readonly half?: number;
  readonly min?: V2;
  readonly max?: V2;
  readonly boxes?: readonly NavRect[];
  readonly maxStep?: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

export function gridFromBoxes(world: World, desc: BoxGridDesc = {}): Got<Navigation> {
  const width = desc.width ?? 32;
  const height = desc.height ?? 32;
  const cellSize = desc.cellSize ?? 1;
  const origin = desc.origin ?? { x: 0, y: 0 };
  const border = desc.border ?? 0;
  const boxes = desc.boxes ?? [];
  const pad = desc.pad ?? 0;
  const costs = new Uint8Array(width * height);
  costs.fill(1);
  for (let row = 0; row < height; row++) {
    const cy = origin.y + (row + 0.5) * cellSize;
    for (let col = 0; col < width; col++) {
      if (col < border || col >= width - border || row < border || row >= height - border) {
        costs[row * width + col] = 0;
        continue;
      }
      const cx = origin.x + (col + 0.5) * cellSize;
      for (const b of boxes) {
        if (Math.abs(cx - b.center.x) <= b.halfSize.x + pad && Math.abs(cy - b.center.y) <= b.halfSize.y + pad) {
          costs[row * width + col] = 0;
          break;
        }
      }
    }
  }
  return calls.nav.grid(world as unknown as W, { width, height, cellSize, origin, costs } as never) as Got<Navigation>;
}

export function slideBox(from: V2, to: V2, desc: SlideBoxDesc = {}): V2 {
  const half = desc.half ?? 0;
  const min = desc.min ?? { x: 0, y: 0 };
  const max = desc.max ?? { x: 0, y: 0 };
  const boxes = desc.boxes ?? [];
  const maxStep = desc.maxStep ?? 0;
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const steps = maxStep > 0 ? Math.max(1, Math.ceil(Math.sqrt(dx * dx + dy * dy) / maxStep)) : 1;
  let x = from.x;
  let y = from.y;
  for (let s = 1; s <= steps; s++) {
    // One step goes straight to the target; several split the way evenly.
    const nx = clamp(maxStep > 0 ? from.x + (dx * s) / steps : to.x, min.x, max.x);
    const ny = clamp(maxStep > 0 ? from.y + (dy * s) / steps : to.y, min.y, max.y);
    let rx = nx;
    for (const b of boxes) {
      const minX = b.halfSize.x + half;
      const minY = b.halfSize.y + half;
      if (Math.abs(y - b.center.y) < minY && Math.abs(rx - b.center.x) < minX) {
        rx = x <= b.center.x ? b.center.x - minX : b.center.x + minX;
      }
    }
    x = clamp(rx, min.x, max.x);
    let ry = ny;
    for (const b of boxes) {
      const minX = b.halfSize.x + half;
      const minY = b.halfSize.y + half;
      if (Math.abs(x - b.center.x) < minX && Math.abs(ry - b.center.y) < minY) {
        ry = y <= b.center.y ? b.center.y - minY : b.center.y + minY;
      }
    }
    y = clamp(ry, min.y, max.y);
  }
  return { x, y };
}
