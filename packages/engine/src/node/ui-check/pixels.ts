import type { Image } from "../png.ts";
import { PICTURES, type Rect4, type UiDump, type UiElementDump, type UiFrameSnapshot } from "./schema.ts";

const r2 = (x: number) => Math.round(x * 100) / 100;
/** Relative luminance (WCAG) of an sRGB byte triple. */
export function luminance(r: number, g: number, b: number): number {
  const c = (v: number) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * c(r) + 0.7152 * c(g) + 0.0722 * c(b);
}

export const median = (xs: number[]) => {
  if (xs.length === 0) return 0;
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.floor(s.length / 2)]!;
};
export const pct = (xs: number[], p: number) => {
  if (xs.length === 0) return 0;
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor(p * s.length))]!;
};

export interface TextBox {
  /** The element's index in the dump: ids repeat (every label's own "Text"), so a box is found by it. */
  index: number;
  id: string;
  text: string;
  contrast: number;
  /** The tallest run of ink rows, px: a line's ascenders to its descenders. */
  ink: number;
}

/**
 * Whether an element's text is read as text: not a picture (og-ui reports
 * an icon's name as its text), not cut by a scroll container (a sliver of a
 * line is no measure of it) and not a disabled control or inside one (WCAG
 * exempts inactive controls from contrast). The dump names each element's
 * `kind`, `clipped` and `disabled`.
 */
/**
 * Whether a text element's contrast is gated (§16.5): live text on a UI
 * ground. Text drawn in a dimmed ink (inkMuted, inkFaint) is dimmed on
 * purpose, and text whose centre the UI's grounds cover less than half of,
 * composited (a plate's translucent gradient under its scanlines covers it
 * as one ground), is HUD over the scene: both are judged by eye.
 */
export function gated(f: Pick<UiFrameSnapshot, "texts" | "grounds" | "dimInks">, e: UiElementDump): boolean {
  const inside = (r: Rect4, x: number, y: number) => x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];
  const cx = e.x + e.width / 2, cy = e.y + e.height / 2;
  const same = (a: number[], b: number[]) => a.length >= 3 && b.length >= 3 && [0, 1, 2].every((k) => Math.abs(a[k]! - b[k]!) < 0.004);
  const drawn = f.texts.filter((t) => inside([e.x - 1, e.y - 1, e.width + 2, e.height + 2], t.bounds[0] + t.bounds[2] / 2, t.bounds[1] + t.bounds[3] / 2));
  if (drawn.length > 0 && f.dimInks && drawn.every((t) => f.dimInks!.some((d) => same(t.color, d)))) return false;
  if (f.grounds) {
    let clear = 1;
    for (const g of f.grounds) if (inside(g as Rect4, cx, cy)) clear *= 1 - Math.min(1, g[4] ?? 1);
    if (1 - clear < 0.5) return false;
  }
  return true;
}

/** A run the layout draws an element's text in: its ink's luminance and the part of its line box in view, CSS px. */
interface LaidRun {
  ink: number;
  box: Rect4;
}

/**
 * The run the layout draws an element's text in, where it can be read
 * (null where it draws none): a run of it drawn at half its colour's alpha or more (not faded out,
 * not mid-fade) with at least 60 % of its line's height and 6 px of its width
 * (60 % of a narrower run's: a lone "1") in view. Such text is measured even when a scroll cuts its element, and
 * when it shows no ink at all it reads 1:1: the most invisible line is the
 * one that most needs reporting ("Inventory" in navy on indigo). "hidden"
 * where the frame draws text but none of this element's at half alpha or
 * more: faded out (a world prompt past its maxDistance) or not drawn, it is
 * not measured, as the pixels under it are no text of its.
 */
export function laidRun(f: Pick<UiFrameSnapshot, "texts">, e: UiElementDump): LaidRun | null | "hidden" {
  // The run most in view gives the ink (a meter's label is two runs in two inks, each clipped to its part).
  let best: LaidRun | null = null, most = 0, drawn = false;
  for (const t of f.texts) {
    if ((t.color[3] ?? 1) < 0.5) continue;
    const [bx, by, bw, bh] = t.bounds;
    drawn ||= bx < e.x + e.width && bx + bw > e.x && by < e.y + e.height && by + bh > e.y;
    const x0 = Math.max(bx, t.clip[0], e.x - 1), y0 = Math.max(by, t.clip[1], e.y - 1);
    const x1 = Math.min(bx + bw, t.clip[0] + t.clip[2], e.x + e.width + 1), y1 = Math.min(by + bh, t.clip[1] + t.clip[3], e.y + e.height + 1);
    // A run is in view when most of its own height and width are (a lone "1" is a run 5 px wide).
    if (y1 - y0 < 0.6 * bh || x1 - x0 < Math.min(6, 0.6 * bw) || (x1 - x0) * (y1 - y0) <= most) continue;
    most = (x1 - x0) * (y1 - y0);
    // The run's colour is linear RGB: its relative luminance directly.
    best = { ink: 0.2126 * t.color[0]! + 0.7152 * t.color[1]! + 0.0722 * t.color[2]!, box: [x0, y0, x1 - x0, y1 - y0] };
  }
  return best === null && !drawn && f.texts.length > 0 ? "hidden" : best;
}

function readsAsText(e: UiElementDump, byId: Map<string, UiElementDump>, laid = false): boolean {
  if (PICTURES.has(e.kind ?? "") || (e.clipped && !laid)) return false;
  for (let at: UiElementDump | undefined = e, n = 0; at && n < 64; at = at.parent ? byId.get(at.parent) : undefined, n++) {
    if (at.disabled) return false;
  }
  return true;
}

/**
 * What a dialog's or a tutorial's scrim covers: the elements built before the
 * topmost `modal` or `spotlight` layer and outside it, dimmed on purpose
 * (what shows through a spotlight's `hole` is not).
 */
function behindScrim(ui: UiDump): Set<number> {
  const out = new Set<number>();
  const els = ui.elements;
  let d = -1;
  for (let i = 0; i < els.length; i++) if (els[i]!.kind === "modal" || els[i]!.kind === "spotlight") d = i;
  if (d < 0) return out;
  const byId = new Map(els.map((e) => [e.id, e]));
  const inside = (e: UiElementDump) => {
    for (let at: UiElementDump | undefined = e, n = 0; at && n < 64; at = at.parent ? byId.get(at.parent) : undefined, n++) if (at === els[d]) return true;
    return false;
  };
  const holes = els.filter((e) => e.kind === "hole" && inside(e));
  for (let i = 0; i < d; i++) {
    const e = els[i]!;
    const cx = e.x + e.width / 2, cy = e.y + e.height / 2;
    if (!holes.some((h) => cx >= h.x && cx <= h.x + h.width && cy >= h.y && cy <= h.y + h.height)) out.add(i);
  }
  return out;
}

/**
 * The ground behind a line's glyphs, from its pixels' luminances and its
 * ink's: the pixels split in two (two means, seeded at the pixel nearest
 * the ink and the one farthest from it), and the median of the side away
 * from the ink. However much of the box the glyphs fill (a bold line can
 * fill half of it), the ground is what lies behind them; scanlines and a
 * gradient's slope stay in it.
 */
function behindGlyphs(lum: number[], ink: number): number {
  let near = lum[0]!, far = lum[0]!;
  for (const v of lum) {
    if (Math.abs(v - ink) < Math.abs(near - ink)) near = v;
    if (Math.abs(v - ink) > Math.abs(far - ink)) far = v;
  }
  let side: number[] = lum;
  for (let k = 0; k < 8 && near !== far; k++) {
    const glyph: number[] = [], ground: number[] = [];
    for (const v of lum) (Math.abs(v - near) < Math.abs(v - far) ? glyph : ground).push(v);
    side = ground;
    const mean = (xs: number[], or: number) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : or);
    const [n, f] = [mean(glyph, near), mean(ground, far)];
    if (n === near && f === far) break;
    [near, far] = [n, f];
  }
  return median(side.length ? side : lum);
}

/**
 * The text elements of a frame: the contrast between ink and ground, and the
 * height of the ink's lines, read where the text draws, as a WCAG tool reads
 * a rendered page: over the line box of the run `laid` names (the element's
 * rectangle, inset from its rounded ends, where the layout names none), the
 * ground is the composited pixels behind the glyphs, the median of those
 * nearer the line's median than the run's ink (the panels, gradients,
 * scanlines and plates under it, as drawn; a right-aligned "K" in a wide
 * cell is read on its own line, not on the cell's far end). The ink is measured
 * over the text's own glyphs, not the rectangle: the glyph pixels are those
 * at least half-way from the ground to the strongest ink (nearer the text's
 * colour than the ground's), and the ink is the mean of the farthest
 * twentieth of them, the glyph cores the eye reads (for a line of text
 * that fills its rectangle, what its 1 % farthest pixels read); so a short word in a wide label
 * (kestrel-stair FINDINGS #20: "You" on a 356 px row) reads what its
 * letters show, not its antialiased edges diluted by the empty rest. A
 * rectangle with no ink is not drawn (covered by a transition, faded out)
 * and is left out, unless `laid` says the layout draws it at full ink: then
 * it is measured cut by a scroll too, no ink reads 1:1, and its known ink
 * says which side of the ground the glyphs are on (a vote of the pixels is
 * a coin toss on a textured ground: cartoon's dark "Inventory" read as
 * light, 1.74:1 for 5.6:1).
 */
export function textBoxes(img: Image, ui: UiDump, laid: (n: number) => { ink: number; box: Rect4 } | null | "hidden" = () => null): TextBox[] {
  const out: TextBox[] = [];
  const byId = new Map(ui.elements.map((e) => [e.id, e]));
  const dimmed = behindScrim(ui);
  for (const [n, e] of ui.elements.entries()) {
    const laidAs = laid(n);
    if (laidAs === "hidden") continue;
    const known = laidAs === null ? null : laidAs.ink;
    const drawn = known !== null;
    if (dimmed.has(n) || !/[\p{L}\p{N}]/u.test(e.text) || !readsAsText(e, byId, drawn) || e.width < 6 || e.height < 6) continue;
    // The line the text draws in; without one the element, a pill's rounded ends (what is behind it) inset.
    const ix = e.width > 3 * e.height ? Math.min(e.height / 2, 12) : 0, iy = e.height * 0.12;
    const [rx, ry, rw, rh] = laidAs?.box ?? [e.x + ix, e.y + iy, e.width - 2 * ix, e.height - 2 * iy];
    const x0 = Math.max(0, Math.floor(rx)), y0 = Math.max(0, Math.floor(ry));
    const x1 = Math.min(img.width, Math.ceil(rx + rw)), y1 = Math.min(img.height, Math.ceil(ry + rh));
    if (x1 - x0 < 3 || y1 - y0 < 3) continue;
    const w = x1 - x0;
    const lum: number[] = [];
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
      const i = (y * img.width + x) * 4;
      lum.push(luminance(img.rgba[i]!, img.rgba[i + 1]!, img.rgba[i + 2]!));
    }
    const ground = known === null ? median(lum) : behindGlyphs(lum, known);
    // The glyphs' side of the ground: the known ink's, else the side most of the strong pixels are.
    const side = known === null ? null : known > ground;
    const dev = lum.map((v) => (side === null || v > ground === side ? Math.abs(v - ground) : 0));
    // The strongest ink (a few pixels short of the very farthest, so one
    // stray pixel does not set it), then the glyphs: every pixel at least
    // half-way to it, on that side.
    const peak = pct(dev, 0.998);
    if (peak < 0.01) {
      if (drawn) out.push({ index: n, id: e.id, text: e.text, contrast: 1, ink: 0 });
      continue;
    }
    let up = 0, down = 0;
    for (let k = 0; k < lum.length; k++) {
      if (dev[k]! < peak / 2) continue;
      if (lum[k]! > ground) up++;
      else down++;
    }
    const light = side ?? up >= down;
    const glyphs: number[] = [];
    for (let k = 0; k < lum.length; k++) if (dev[k]! >= peak / 2 && (lum[k]! > ground) === light) glyphs.push(dev[k]!);
    // Their cores: the farthest twentieth (what the 1 % farthest of a
    // rectangle a line of text fills reads, the measure before glyphs).
    const core = pct(glyphs, 0.95);
    let sum = 0, cores = 0;
    for (let k = 0; k < lum.length; k++) {
      if (dev[k]! >= core && dev[k]! >= peak / 2 && (lum[k]! > ground) === light) {
        sum += lum[k]!;
        cores++;
      }
    }
    const ink = sum / Math.max(1, cores);
    // The ink's rows, as before for a text that fills its rectangle; a
    // sparse one's from its glyphs.
    const far = Math.max(pct(dev, 0.99), peak / 2);
    const contrast = (Math.max(ink, ground) + 0.05) / (Math.min(ink, ground) + 0.05);
    const rows: boolean[] = [];
    for (let y = 0; y < y1 - y0; y++) {
      let any = false;
      for (let x = 0; x < w && !any; x++) any = dev[y * w + x]! >= far / 4 && (lum[y * w + x]! > ground) === light;
      rows.push(any);
    }
    const runs: number[] = [];
    let run = 0;
    // A run of ink rows, bridging one-row gaps (thin strokes between a glyph's bars).
    for (let y = 0; y <= rows.length; y++) {
      if (rows[y] || (rows[y - 1] && rows[y + 1])) run++;
      else if (run > 0) {
        runs.push(run);
        run = 0;
      }
    }
    out.push({ index: n, id: e.id, text: e.text, contrast: r2(contrast), ink: Math.max(0, ...runs.filter((h) => h >= 2)) });
  }
  return out;
}
