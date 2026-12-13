// Writes the game's assets/ from the generated art in art/generated/ (both
// pinned in og-assets.json; neither is in Git). The images were generated
// with origin's generate_image (gpt-image-2.6) on a flat magenta ground.
//
// Only regeneration needs Python 3 with Pillow (tested with Pillow 13.0.0).
//   bun art/prepare.ts            (from showcase/pixel-2d)
//
// What it writes:
//   assets/hero/<clip>.png        animated PNGs cut from the hero sheet's grid,
//                                 magenta kept: the flipbook keys and aligns them
//   assets/slime, wisp, ember     the same for the creatures and the pickup
//   assets/props/<name>.png       one still per prop cell, magenta kept
//   assets/sway/<name>.png        two of the plants keyed to alpha, for og.Wind
//   assets/backdrop/<layer>.png   parallax layers keyed to alpha, cut to whole tiles
//   assets/golem/golem.png        the golem's stones keyed and brought to its
//                                 own pixel grid (a 2D rig's texture keeps its size)
//   assets/tiles/terrain.png      the painted terrain tiles (art/tiles.ts)
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { decode, encode, encodeAnimated, image, type Image } from "./png.ts";
import { terrainSheet } from "./tiles.ts";

const ROOT = join(import.meta.dir, "..");
const read = (name: string) => decode(new Uint8Array(readFileSync(join(ROOT, "art", "generated", `${name}.png`))));
function write(path: string, bytes: Uint8Array): void {
  mkdirSync(dirname(join(ROOT, path)), { recursive: true });
  writeFileSync(join(ROOT, path), bytes);
  console.log(`wrote ${path} (${bytes.length} B)`);
}

function crop(src: Image, x0: number, y0: number, w: number, h: number): Image {
  const out = image(w, h);
  for (let y = 0; y < h; y++) out.px.set(src.px.subarray(((y0 + y) * src.w + x0) * 4, ((y0 + y) * src.w + x0 + w) * 4), y * w * 4);
  return out;
}

/** How far a texel is from the generator's magenta ground (0 on it). */
const keyDistance = (p: Uint8Array, o: number) => Math.max(255 - p[o]!, p[o + 1]!, 255 - p[o + 2]!);
const isKey = (p: Uint8Array, o: number) => keyDistance(p, o) < 48;

/** The ground keyed to alpha 0, with the pink fringe it leaves on edges pulled back to the nearest opaque colour. */
function keyed(src: Image): Image {
  const out = { w: src.w, h: src.h, px: new Uint8Array(src.px) };
  const fringe = (o: number) => {
    const [r, g, b] = [out.px[o]!, out.px[o + 1]!, out.px[o + 2]!];
    return r > 150 && b > 150 && g < 110;
  };
  for (let o = 0; o < out.px.length; o += 4) if (isKey(out.px, o) || fringe(o)) out.px.set([0, 0, 0, 0], o);
  return out;
}

/** The grid cell (column c, row r) of an image cut in `cols` x `rows`. */
function cell(src: Image, cols: number, rows: number, c: number, r: number): Image {
  const x0 = Math.round((c * src.w) / cols), x1 = Math.round(((c + 1) * src.w) / cols);
  const y0 = Math.round((r * src.h) / rows), y1 = Math.round(((r + 1) * src.h) / rows);
  return crop(src, x0, y0, x1 - x0, y1 - y0);
}

/**
 * Row `r` of `rows` cut into its `n` figures: each connected shape of the
 * row goes to the grid column its centre lies in (a slash arc, a cape or a
 * loose leaf crossing into the next column stays with its own figure).
 * Every frame is its column widened by `margin` on each side, only its own
 * shapes copied, magenta around them.
 */
function figures(src: Image, rows: number, r: number, n: number, margin = 64): Image[] {
  const y0 = Math.round((r * src.h) / rows), y1 = Math.round(((r + 1) * src.h) / rows);
  const h = y1 - y0;
  const owner = new Int16Array(src.w * h).fill(-1);
  const colW = src.w / n;
  for (let i = 0; i < owner.length; i++) {
    const x = i % src.w, y = Math.floor(i / src.w) + y0;
    if (owner[i] !== -1 || isKey(src.px, (y * src.w + x) * 4)) continue;
    const members = [i];
    owner[i] = -2;
    let sx = 0;
    for (let k = 0; k < members.length; k++) {
      const j = members[k]!;
      const mx = j % src.w, my = Math.floor(j / src.w);
      sx += mx;
      for (let dy = -1; dy <= 1; dy++)
        for (let dx = -1; dx <= 1; dx++) {
          const nx = mx + dx, ny = my + dy, q = ny * src.w + nx;
          if (nx < 0 || ny < 0 || nx >= src.w || ny >= h || owner[q] !== -1) continue;
          if (isKey(src.px, ((ny + y0) * src.w + nx) * 4)) continue;
          owner[q] = -2;
          members.push(q);
        }
    }
    const col = Math.min(n - 1, Math.floor(sx / members.length / colW));
    for (const j of members) owner[j] = col;
  }
  const w = Math.ceil(colW) + 2 * margin;
  return Array.from({ length: n }, (_, c) => {
    const out = image(w, h);
    for (let o = 0; o < out.px.length; o += 4) out.px.set([255, 0, 255, 255], o);
    const left = Math.round(c * colW) - margin;
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const sx = left + x;
        if (sx < 0 || sx >= src.w || owner[y * src.w + sx] !== c) continue;
        out.px.set(src.px.subarray(((y + y0) * src.w + sx) * 4, ((y + y0) * src.w + sx) * 4 + 4), (y * w + x) * 4);
      }
    for (let y = 0; y < h; y++) for (let x = 0; x < src.w; x++) if (owner[y * src.w + x] === c && (x < left || x >= left + w)) throw new Error(`row ${r} figure ${c} reaches past its margin at x ${x}`);
    return out;
  });
}

/** Every shape of an image in a `cols` x `rows` layout, each cell's shapes (by their centres) cut to their bounds plus 8 pixels of magenta. */
function pieces(src: Image, cols: number, rows: number): Image[] {
  const owner = new Int16Array(src.w * src.h).fill(-1);
  const boxes = Array.from({ length: cols * rows }, () => [Infinity, Infinity, -1, -1]);
  for (let i = 0; i < owner.length; i++) {
    if (owner[i] !== -1 || isKey(src.px, i * 4)) continue;
    const members = [i];
    owner[i] = -2;
    let [sx, sy] = [0, 0];
    for (let k = 0; k < members.length; k++) {
      const j = members[k]!;
      const mx = j % src.w, my = Math.floor(j / src.w);
      sx += mx, (sy += my);
      for (let dy = -1; dy <= 1; dy++)
        for (let dx = -1; dx <= 1; dx++) {
          const nx = mx + dx, ny = my + dy, q = ny * src.w + nx;
          if (nx < 0 || ny < 0 || nx >= src.w || ny >= src.h || owner[q] !== -1 || isKey(src.px, q * 4)) continue;
          owner[q] = -2;
          members.push(q);
        }
    }
    const c = Math.min(cols - 1, Math.floor((sx / members.length / src.w) * cols));
    const r = Math.min(rows - 1, Math.floor((sy / members.length / src.h) * rows));
    const cellIndex = r * cols + c;
    const box = boxes[cellIndex]!;
    for (const j of members) {
      owner[j] = cellIndex;
      const x = j % src.w, y = Math.floor(j / src.w);
      box[0] = Math.min(box[0]!, x), (box[1] = Math.min(box[1]!, y)), (box[2] = Math.max(box[2]!, x)), (box[3] = Math.max(box[3]!, y));
    }
  }
  return boxes.map((box, cellIndex) => {
    const [x0, y0] = [box[0]! - 8, box[1]! - 8];
    const [w, h] = [box[2]! - box[0]! + 17, box[3]! - box[1]! + 17];
    const out = image(w, h);
    for (let o = 0; o < out.px.length; o += 4) out.px.set([255, 0, 255, 255], o);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const q = (y0 + y) * src.w + x0 + x;
        if (x0 + x >= 0 && y0 + y >= 0 && x0 + x < src.w && y0 + y < src.h && owner[q] === cellIndex) out.px.set(src.px.subarray(q * 4, q * 4 + 4), (y * w + x) * 4);
      }
    return out;
  });
}

/** Refuses a frame whose figure touches its frame's top or bottom (cut by the row). */
function checkInside(name: string, frames: Image[]): void {
  frames.forEach((f, i) => {
    for (let x = 0; x < f.w; x++)
      for (const y of [0, f.h - 1]) if (!isKey(f.px, (y * f.w + x) * 4)) throw new Error(`${name} frame ${i} touches its row's top or bottom at x ${x}`);
  });
}

function animated(path: string, frames: Image[], fps: number): void {
  checkInside(path, frames);
  write(path, encodeAnimated(frames, Math.round(1000 / fps)));
}

/** Down by `f` (a whole factor), each texel the colour most of its box's opaque texels share, opaque when half its box is. */
function dominant(src: Image, f: number): Image {
  const w = Math.floor(src.w / f), h = Math.floor(src.h / f);
  const out = image(w, h);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const counts = new Map<number, { n: number; r: number; g: number; b: number }>();
      let opaque = 0;
      for (let dy = 0; dy < f; dy++)
        for (let dx = 0; dx < f; dx++) {
          const o = ((y * f + dy) * src.w + x * f + dx) * 4;
          if (src.px[o + 3]! < 128) continue;
          opaque++;
          const k = ((src.px[o]! >> 3) << 10) | ((src.px[o + 1]! >> 3) << 5) | (src.px[o + 2]! >> 3);
          const e = counts.get(k) ?? { n: 0, r: 0, g: 0, b: 0 };
          e.n++, (e.r += src.px[o]!), (e.g += src.px[o + 1]!), (e.b += src.px[o + 2]!);
          counts.set(k, e);
        }
      if (opaque * 2 < f * f) continue;
      let best = { n: 0, r: 0, g: 0, b: 0 };
      for (const e of counts.values()) if (e.n > best.n) best = e;
      out.px.set([Math.round(best.r / best.n), Math.round(best.g / best.n), Math.round(best.b / best.n), 255], (y * w + x) * 4);
    }
  return out;
}

/** The rows of `src` from `y0` to `y1`, `w` wide from the left. */
const band = (src: Image, y0: number, y1: number, w = src.w) => crop(src, 0, y0, w, y1 - y0);

// The hero: 6 columns by 4 rows (idle, run, jump, attack).
{
  const sheet = read("hero");
  const row = (r: number, cols: number[]) => {
    const all = figures(sheet, 4, r, 6);
    return cols.map((c) => all[c]!);
  };
  animated("assets/hero/idle.png", row(0, [0, 1, 2, 3, 4, 5]), 8);
  animated("assets/hero/run.png", row(1, [0, 1, 2, 3, 4, 5]), 12);
  animated("assets/hero/rise.png", row(2, [1, 2]), 10);
  animated("assets/hero/fall.png", row(2, [3, 4]), 10);
  animated("assets/hero/land.png", row(2, [5, 0]), 14);
  animated("assets/hero/attack.png", row(3, [0, 1, 2, 3, 4, 5]), 16);
}

// The slime: 6 by 2 (hop, splat); the moth: 6 by 1; the ember: 6 by 1.
{
  const slime = read("slime");
  animated("assets/slime/hop.png", figures(slime, 2, 0, 6), 10);
  animated("assets/slime/splat.png", figures(slime, 2, 1, 6), 14);
  animated("assets/wisp/fly.png", figures(read("wisp"), 1, 0, 6), 12);
  animated("assets/ember/spin.png", figures(read("ember"), 1, 0, 6), 10);
}

// The props: 4 by 4 cells, one still each.
{
  const props = read("props");
  const names = [
    "lamp-post", "signpost", "pillar", "shrine",
    "grass", "ferns", "glowcaps", "redcaps",
    "boulder", "rocks", "stump", "crate",
    "vine", "flower-bush", "log", "fence",
  ];
  const cut = pieces(props, 4, 4);
  names.forEach((name, i) => write(`assets/props/${name}.png`, encode(cut[i]!)));
  // Two plants keyed to alpha as textures of their own, which the cook cuts
  // into the parts og.Wind moves (content/sway/*.ts).
  for (const name of ["ferns", "flower-bush"]) write(`assets/sway/${name}.png`, encode(keyed(cut[names.indexOf(name)]!)));
}

/** `src` followed by its mirror image: a strip whose two ends meet, so a repeating layer has no seam. */
function looped(src: Image): Image {
  const out = image(src.w * 2, src.h);
  for (let y = 0; y < src.h; y++)
    for (let x = 0; x < src.w; x++) {
      const o = (y * src.w + x) * 4;
      const px = src.px.subarray(o, o + 4);
      out.px.set(px, (y * out.w + x) * 4);
      out.px.set(px, (y * out.w + out.w - 1 - x) * 4);
    }
  return out;
}

// The parallax layers, keyed, looped and cut to whole tiles of their
// maps (content/backdrop/*.ts): the sky 12 x 4 tiles of 209 source pixels,
// the mountains 10 x 3 and the ruins 10 x 4 of 250, the forest 6 x 3 of 418.
{
  write("assets/backdrop/sky.png", encode(looped(band(read("sky"), 418, 1254))));
  write("assets/backdrop/mountains.png", encode(looped(keyed(band(read("mountains"), 504, 1254, 1250)))));
  write("assets/backdrop/ruins.png", encode(looped(keyed(band(read("ruins"), 254, 1254, 1250)))));
  write("assets/backdrop/forest.png", encode(looped(keyed(read("forest")))));
}

// The golem: keyed, then down to its own pixel grid (the generator drew it
// about 12 source pixels a pixel), so the rig's texture is pixel art at the
// world's 16 pixels a metre.
{
  const golem = dominant(keyed(read("golem")), 12);
  write("assets/golem/golem.png", encode(golem));
  // Its stones: each connected opaque region's bounds (the rig's regions).
  const seen = new Uint8Array(golem.w * golem.h);
  const parts: number[][] = [];
  for (let i = 0; i < seen.length; i++) {
    if (seen[i] || golem.px[i * 4 + 3]! === 0) continue;
    const stack = [i];
    seen[i] = 1;
    let [x0, y0, x1, y1, n] = [golem.w, golem.h, 0, 0, 0];
    while (stack.length) {
      const j = stack.pop()!;
      const x = j % golem.w, y = Math.floor(j / golem.w);
      [x0, y0, x1, y1, n] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y), n + 1];
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]] as const) {
        const nx = x + dx, ny = y + dy, k = ny * golem.w + nx;
        if (nx >= 0 && ny >= 0 && nx < golem.w && ny < golem.h && !seen[k] && golem.px[k * 4 + 3]! > 0) {
          seen[k] = 1;
          stack.push(k);
        }
      }
    }
    if (n >= 6) parts.push([x0, y0, x1 - x0 + 1, y1 - y0 + 1, n]);
  }
  console.log(`golem ${golem.w}x${golem.h}, stones [x, y, w, h, texels]:\n${parts.map((p) => JSON.stringify(p)).join("\n")}`);
}

write("assets/tiles/terrain.png", encode(terrainSheet()));
