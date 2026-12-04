// The terrain tiles, painted texel by texel at 16 x 16 logical pixels and
// drawn 4x (64 source pixels a tile) inside a magenta border: the flipbook
// content/tiles/terrain.ts keys the border away and the tile set
// content/tiles/terrain-set.ts reads its #sheet, which the cook conforms
// back to 16 texels a tile (ArtPixels.unit 16 at map unit 1).
//
// Tiles, row-major in 8 columns (TILE in src/level.ts names them):
//   0-15   moss earth, bitmask16 terrain (N 1, E 2, S 4, W 8 filled)
//   16-31  ruin stone, bitmask16 terrain
//   32-34  bridge planks: left end, middle, right end (one-way)
//   35     bridge post
//   36-37  bramble (hazard), left and right halves
//   38-47  earth and stone fill variants
import { image, type Image } from "./png.ts";

const T = 16;
export const SCALE = 4;
export const BORDER = 8;
export const COLUMNS = 8;
export const ROWS = 6;
const KEY: RGB = [255, 0, 255];

type RGB = [number, number, number];
const hex = (s: string): RGB => [parseInt(s.slice(1, 3), 16), parseInt(s.slice(3, 5), 16), parseInt(s.slice(5, 7), 16)];

const C = {
  ink: hex("#140f1a"),
  grass: [hex("#1d3b2c"), hex("#2b5a35"), hex("#3f7f3b"), hex("#62a744"), hex("#9fd35a")],
  dirt: [hex("#1e1218"), hex("#331c1f"), hex("#4b2a25"), hex("#653a2c"), hex("#7f4f35")],
  pebble: [hex("#5b4a4a"), hex("#86726a"), hex("#b19d8a")],
  root: hex("#2a1a14"),
  stone: [hex("#1c1f2c"), hex("#2d3346"), hex("#434c66"), hex("#5d6886"), hex("#8691ad")],
  wood: [hex("#24150f"), hex("#45291a"), hex("#6b4226"), hex("#93623a"), hex("#b98552")],
  thorn: [hex("#1b1420"), hex("#3a2236"), hex("#5c2f45"), hex("#8b3f4f"), hex("#d0566a")],
};

/** A repeatable value in 0..1 for a texel of a tile. */
function noise(x: number, y: number, s: number): number {
  let h = (x * 374761393 + y * 668265263 + s * 2147483647) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177) >>> 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

class Tile {
  px: (RGB | null)[] = Array(T * T).fill(null);
  set(x: number, y: number, c: RGB | null): void {
    if (x >= 0 && y >= 0 && x < T && y < T) this.px[y * T + x] = c;
  }
  get(x: number, y: number): RGB | null {
    return x >= 0 && y >= 0 && x < T && y < T ? this.px[y * T + x]! : null;
  }
}

const N = 1, E = 2, S = 4, W = 8;

/** Earth: speckled soil with pebbles and roots; grass on an open top, a dark lip on open sides and a rooted underside. */
function earth(mask: number, seed: number): Tile {
  const t = new Tile();
  for (let y = 0; y < T; y++)
    for (let x = 0; x < T; x++) {
      const n = noise(x >> 1, y >> 1, seed) * 0.7 + noise(x, y, seed + 9) * 0.3;
      t.set(x, y, C.dirt[n < 0.28 ? 1 : n < 0.8 ? 2 : 3]!);
    }
  // Pebbles and a root or two.
  for (let k = 0; k < 3; k++) {
    const px = 2 + Math.floor(noise(k, 1, seed) * 11), py = 5 + Math.floor(noise(k, 2, seed) * 9);
    t.set(px, py, C.pebble[1]!); t.set(px + 1, py, C.pebble[2]!); t.set(px, py + 1, C.pebble[0]!); t.set(px + 1, py + 1, C.pebble[1]!);
  }
  if (noise(5, 5, seed) < 0.6) {
    let rx = 3 + Math.floor(noise(6, 6, seed) * 10);
    for (let y = 6; y < 14; y++) { t.set(rx, y, C.root); if (noise(rx, y, seed) < 0.35) rx += noise(y, rx, seed) < 0.5 ? -1 : 1; }
  }
  const open = (b: number) => (mask & b) === 0;
  // Open sides: a darker lip two texels deep, its outer column darkest.
  if (open(W)) for (let y = 0; y < T; y++) { t.set(0, y, C.dirt[0]!); t.set(1, y, C.dirt[1]!); }
  if (open(E)) for (let y = 0; y < T; y++) { t.set(T - 1, y, C.dirt[0]!); t.set(T - 2, y, C.dirt[1]!); }
  // An open underside: roots hanging into the air, the bottom row cut ragged.
  if (open(S)) {
    for (let x = 0; x < T; x++) {
      t.set(x, T - 2, C.dirt[1]!);
      t.set(x, T - 1, noise(x, 3, seed) < 0.55 ? C.dirt[0]! : null);
    }
    for (let k = 0; k < 2; k++) { const rx = 3 + Math.floor(noise(k, 7, seed) * 10); t.set(rx, T - 1, C.root); t.set(rx, T - 2, C.root); }
  }
  // An open top: four rows of lit grass over a shadow line, blade tips in the top row.
  if (open(N)) {
    for (let x = 0; x < T; x++) {
      const tip = noise(x, 11, seed);
      t.set(x, 0, tip < 0.42 ? C.grass[3]! : tip < 0.55 ? C.grass[4]! : null);
      t.set(x, 1, C.grass[noise(x, 12, seed) < 0.3 ? 4 : 3]!);
      t.set(x, 2, C.grass[noise(x, 13, seed) < 0.5 ? 3 : 2]!);
      t.set(x, 3, C.grass[2]!);
      t.set(x, 4, C.grass[noise(x, 14, seed) < 0.6 ? 1 : 2]!);
      // Moss drips into the soil.
      const drip = noise(x, 15, seed);
      if (drip < 0.3) t.set(x, 5, C.grass[1]!);
      if (drip < 0.12) t.set(x, 6, C.grass[0]!);
      t.set(x, drip < 0.3 ? 6 + (drip < 0.12 ? 1 : 0) : 5, C.dirt[1]!);
    }
    // Grass wraps over an open side.
    if (open(W)) for (let y = 0; y < 6; y++) { t.set(0, y, y < 1 ? null : C.grass[1]!); t.set(1, y, C.grass[y < 2 ? 3 : 2]!); }
    if (open(E)) for (let y = 0; y < 6; y++) { t.set(T - 1, y, y < 1 ? null : C.grass[1]!); t.set(T - 2, y, C.grass[y < 2 ? 3 : 1]!); }
  }
  // Rounded outer corners.
  const corner = (cx: number, cy: number, dx: number, dy: number) => { t.set(cx, cy, null); t.set(cx + dx, cy, t.get(cx + dx, cy) && C.ink); t.set(cx, cy + dy, t.get(cx, cy + dy) && C.ink); };
  if (open(N) && open(W)) corner(0, 0, 1, 1);
  if (open(N) && open(E)) corner(T - 1, 0, -1, 1);
  if (open(S) && open(W)) corner(0, T - 1, 1, -1);
  if (open(S) && open(E)) corner(T - 1, T - 1, -1, -1);
  return t;
}

/** Ruin stone: staggered blocks with lit top edges and dark mortar, moss on an open top. */
function stone(mask: number, seed: number): Tile {
  const t = new Tile();
  for (let y = 0; y < T; y++) {
    const course = Math.floor(y / 5);
    const off = course % 2 ? 4 : 0;
    for (let x = 0; x < T; x++) {
      const bx = (x + off) % 8, by = y % 5;
      const n = noise(Math.floor((x + off) / 8) + course * 3, course, seed);
      let c = C.stone[n < 0.35 ? 2 : 3]!;
      if (by === 0 || bx === 0) c = C.stone[0]!;
      else if (by === 1 || bx === 1) c = C.stone[4]!;
      else if (by === 4 || bx === 7) c = C.stone[1]!;
      else if (noise(x, y, seed + 3) < 0.08) c = C.stone[1]!;
      t.set(x, y, c);
    }
  }
  const open = (b: number) => (mask & b) === 0;
  if (open(W)) for (let y = 0; y < T; y++) { t.set(0, y, C.stone[0]!); }
  if (open(E)) for (let y = 0; y < T; y++) { t.set(T - 1, y, C.stone[0]!); t.set(T - 2, y, C.stone[1]!); }
  if (open(S)) for (let x = 0; x < T; x++) { t.set(x, T - 1, C.stone[0]!); t.set(x, T - 2, C.stone[1]!); }
  if (open(N)) {
    for (let x = 0; x < T; x++) {
      const m = noise(x, 21, seed);
      t.set(x, 0, m < 0.6 ? C.grass[3]! : C.stone[4]!);
      t.set(x, 1, m < 0.6 ? C.grass[2]! : C.stone[3]!);
      if (m < 0.25) { t.set(x, 2, C.grass[1]!); t.set(x, 3, C.grass[0]!); }
    }
  }
  if (open(N) && open(W)) t.set(0, 0, null);
  if (open(N) && open(E)) t.set(T - 1, 0, null);
  if (open(S) && open(W)) t.set(0, T - 1, null);
  if (open(S) && open(E)) t.set(T - 1, T - 1, null);
  return t;
}

/** Bridge planks: a four-texel deck with nail heads and a rope rail; ends get a post cap. */
function bridge(end: -1 | 0 | 1): Tile {
  const t = new Tile();
  for (let x = 0; x < T; x++) {
    const seam = x % 6 === 0;
    t.set(x, 0, C.wood[4]!);
    t.set(x, 1, seam ? C.wood[1]! : C.wood[3]!);
    t.set(x, 2, seam ? C.wood[1]! : C.wood[2]!);
    t.set(x, 3, C.wood[1]!);
    t.set(x, 4, C.wood[0]!);
    if (x % 6 === 3) t.set(x, 2, C.pebble[1]!);
  }
  // Hanging rope under the deck.
  for (let x = 0; x < T; x++) {
    const y = 6 + Math.round(2 * Math.sin((x / T) * Math.PI));
    t.set(x, y, C.wood[2]!);
  }
  const cap = (x: number) => { for (let y = 0; y < T; y++) { t.set(x, y, C.wood[y < 2 ? 4 : 2]!); t.set(x + 1, y, C.wood[y < 2 ? 3 : 1]!); } };
  if (end === -1) cap(1);
  if (end === 1) cap(T - 3);
  return t;
}

function post(): Tile {
  const t = new Tile();
  for (let y = 0; y < T; y++) for (let x = 6; x < 10; x++) t.set(x, y, C.wood[x === 6 ? 3 : x === 9 ? 1 : 2]!);
  for (let x = 6; x < 10; x++) { t.set(x, 4, C.wood[0]!); t.set(x, 12, C.wood[0]!); }
  return t;
}

/** Brambles: a tangle of thorned stems rising from the tile's bottom. */
function bramble(seed: number): Tile {
  const t = new Tile();
  for (let k = 0; k < 6; k++) {
    let x = 1 + Math.floor(noise(k, 1, seed) * 14);
    const top = 3 + Math.floor(noise(k, 2, seed) * 7);
    for (let y = T - 1; y >= top; y--) {
      t.set(x, y, C.thorn[y < top + 2 ? 3 : 2]!);
      t.set(x + 1, y, C.thorn[1]!);
      if (noise(x, y, seed) < 0.22) { t.set(x - 1, y, C.thorn[4]!); }
      if (noise(y, x, seed) < 0.3) x += noise(x, y, seed + 1) < 0.5 ? -1 : 1;
      x = Math.max(1, Math.min(T - 3, x));
    }
    t.set(x, top - 1, C.thorn[4]!);
  }
  return t;
}

export function terrainSheet(): Image {
  const tiles: Tile[] = [];
  for (let m = 0; m < 16; m++) tiles.push(earth(m, 100 + m));
  for (let m = 0; m < 16; m++) tiles.push(stone(m, 200 + m));
  tiles.push(bridge(-1), bridge(0), bridge(1), post(), bramble(301), bramble(302));
  for (let k = 0; k < 6; k++) tiles.push(earth(15, 400 + k));
  for (let k = 0; k < 4; k++) tiles.push(stone(15, 500 + k));
  const w = COLUMNS * T * SCALE + 2 * BORDER;
  const h = ROWS * T * SCALE + 2 * BORDER;
  const out = image(w, h);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const tx = x - BORDER, ty = y - BORDER;
      let c: RGB = KEY;
      if (tx >= 0 && ty >= 0 && tx < COLUMNS * T * SCALE && ty < ROWS * T * SCALE) {
        const i = Math.floor(ty / (T * SCALE)) * COLUMNS + Math.floor(tx / (T * SCALE));
        const lx = Math.floor((tx % (T * SCALE)) / SCALE), ly = Math.floor((ty % (T * SCALE)) / SCALE);
        c = tiles[i]?.get(lx, ly) ?? KEY;
      }
      out.px.set([c[0], c[1], c[2], 255], (y * w + x) * 4);
    }
  return out;
}
