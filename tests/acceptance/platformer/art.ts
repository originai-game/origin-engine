// The platformer's art, written as PNGs into its assets/ (ignored by Git):
// the release acceptance (tests/acceptance/run.ts) and the frame capture
// (tests/acceptance/frames.ts) run it on their copy of the game.
//
//   bun tests/acceptance/platformer/art.ts [<game dir>]
//
// assets/tiles/terrain.png: four 256 x 256 tiles in a row (grass over dirt,
// dirt, stone, brick) inside an 8-pixel magenta border, which the flipbook's
// chroma key cuts away, so its #sheet is the 1024 x 256 strip of tiles.
// assets/backdrop.png: a dusk sky over two ranges of hills.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { deflateSync } from "node:zlib";

const CRC = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
const crc32 = (b: Uint8Array) => {
  let c = 0xffffffff;
  for (const x of b) c = CRC[(c ^ x) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};

/** An RGB8 PNG of `w` x `h` whose pixel colours `at` gives. */
function png(w: number, h: number, at: (x: number, y: number) => [number, number, number]): Uint8Array {
  const raw = new Uint8Array(h * (1 + w * 3));
  for (let y = 0; y < h; y++) {
    raw[y * (1 + w * 3)] = 0;
    for (let x = 0; x < w; x++) raw.set(at(x, y), y * (1 + w * 3) + 1 + x * 3);
  }
  const chunk = (type: string, data: Uint8Array) => {
    const out = new Uint8Array(12 + data.length);
    const v = new DataView(out.buffer);
    v.setUint32(0, data.length);
    out.set(new TextEncoder().encode(type), 4);
    out.set(data, 8);
    v.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
    return out;
  };
  const ihdr = new Uint8Array(13);
  new DataView(ihdr.buffer).setUint32(0, w);
  new DataView(ihdr.buffer).setUint32(4, h);
  ihdr.set([8, 2, 0, 0, 0], 8);
  const parts = [Uint8Array.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", new Uint8Array())];
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let o = 0;
  for (const p of parts) out.set(p, o), (o += p.length);
  return out;
}

/** A repeatable speckle in 0..1 for a texel. */
const speckle = (x: number, y: number) => (((x * 73856093) ^ (y * 19349663)) >>> 0) % 997 / 997;

const TILE = 256;
const BORDER = 8;
const KEY: [number, number, number] = [255, 0, 255];

function tile(kind: number, x: number, y: number): [number, number, number] {
  const s = speckle(x >> 2, y >> 2) * 24;
  switch (kind) {
    case 0: // grass over dirt
      return y < 56 ? [70 + s, 150 + s, 60] : [120 + s, 82 + s, 50];
    case 1: // dirt
      return [120 + s, 82 + s, 50];
    case 2: // stone, with a dark rim so the tile edge reads
      return x < 12 || y < 12 || x >= TILE - 12 || y >= TILE - 12 ? [60, 62, 70] : [128 + s, 130 + s, 140 + s];
    default: // brick: courses of 64, staggered
      return y % 64 < 8 || (x + (Math.floor(y / 64) % 2) * 64) % 128 < 8 ? [90, 80, 70] : [170 + s, 70 + s / 2, 50];
  }
}

export function writeArt(game: string): void {
  const write = (path: string, bytes: Uint8Array) => {
    mkdirSync(dirname(join(game, path)), { recursive: true });
    writeFileSync(join(game, path), bytes);
  };
  const w = 4 * TILE + 2 * BORDER;
  const h = TILE + 2 * BORDER;
  write("assets/tiles/terrain.png", png(w, h, (x, y) => {
    const tx = x - BORDER;
    const ty = y - BORDER;
    if (tx < 0 || ty < 0 || tx >= 4 * TILE || ty >= TILE) return KEY;
    return tile(Math.floor(tx / TILE), tx % TILE, ty);
  }));
  write("assets/backdrop.png", png(320, 180, (x, y) => {
    const far = 110 + 18 * Math.sin(x / 23) + 9 * Math.sin(x / 7);
    const near = 140 + 14 * Math.sin(x / 31 + 1) + 6 * Math.sin(x / 11);
    if (y > near) return [40, 52, 70];
    if (y > far) return [72, 88, 118];
    const t = y / 180;
    return [Math.round(250 - 120 * t), Math.round(150 - 40 * t), Math.round(110 + 60 * t)];
  }));
}

if (import.meta.main) writeArt(process.argv[2] ?? import.meta.dir);
