// Real-world elevation as a heightmap the terrain cook reads, so a game stands
// on real mountains: the tiles of Terrain Tiles (Mapzen/Tilezen's open
// elevation mosaic on the Registry of Open Data on AWS, no key) that cover a
// longitude/latitude box, resampled onto a regular grid in metres.
//
//   bun scripts/terrain-dem.ts fetch --bbox <west,south,east,north> --samples <columns> --out <file.png>
//                                    [--zoom <z>] [--horizontal <k>] [--vertical <k>]
//
//   --bbox        the box in degrees (WGS84), west < east and south < north, within ±85° of latitude and not across ±180°
//   --samples     the image's columns; its rows follow the box's shape on the ground, so a cell is square but for the rounding of the row count
//   --out         the heightmap: a .png with <file>.json written beside it, or a .ts module (see below)
//   --zoom        the tile zoom read, 0..15 (default: the coarsest whose pixel is no larger than a sample, at most 15)
//   --horizontal  multiplies the ground size the JSON reports (default 1; about 0.5 makes slopes steeper underfoot)
//   --vertical    multiplies the heights the JSON reports (default 1; about 1.4 exaggerates relief)
//
// The image: 16-bit greyscale PNG, 0 the box's lowest sample and 65535 its
// highest. Column 0 is the box's west edge and the last column its east edge;
// row 0 is its north edge and the last row its south edge. Samples sit on the
// edges, as the terrain's do (rows from -z, each from -x), so in the game east
// is +x and north is -z, and a map drawn with north up is not mirrored. Neither
// scale changes a pixel: both only change the metres the JSON states.
//
// <file>.json holds what `file.terrain` needs, { source: { source: <heightmap>,
// height }, size }, and what a credit needs:
//
//   { heightmap, columns, rows,
//     size: [x, z]        metres, after --horizontal
//     height: [min, max]  metres at grey 0 and 65535, after --vertical
//     spacing: [x, z]     metres between samples, after --horizontal
//     horizontal, vertical,
//     bbox: [west, south, east, north], zoom, tiles,
//     source: { name, url, tiles, accessed, citation },
//     attribution: { text, url } }
//
// With `--out <file>.ts` the heights are a module instead, for a terrain whose
// game also reads its heights (og.procgen.heightmap's `heights`, as the cook's
// `source: { kind: "heightfield", field }` takes them): it exports `columns`,
// `rows`, `size`, `heights` (a Float32Array in metres after --vertical, rows
// from the north, to the centimetre) and `credit` (the JSON's bbox, zoom,
// source and attribution). No JSON is written beside it.
//
// The service (https://registry.opendata.aws/terrain-tiles/, documented at
// https://github.com/tilezen/joerd/tree/master/docs): Terrarium tiles at
// https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png,
// 256 px 8-bit RGB in Web Mercator, y from the north, zoom 0..15 (16 answers
// 404), metres = (red * 256 + green + blue / 256) - 32768. A zoom 15 pixel is
// 4.8 m at the equator and 3.4 m at 45°, but the land beneath is mostly 25 to
// 30 m data (EU-DEM, SRTM) and finer only where a country published it. Over
// EU-DEM (measured at Stromboli and the Matterhorn) zoom 14 and 15 are the
// service's enlargement of coarser pixels: a north-south ripple of up to a
// metre at the source's pitch and a kink of a metre or two where tiles meet,
// both faint under a low sun and both absent with `--zoom 13`. A sharp summit
// is as low as the source has it (the Matterhorn is 4354 m, not 4478 m, at
// every zoom from 12). Where a land dataset covers the sea, as EU-DEM does
// round Europe, the sea is 0 m, with an undershoot of metres where a steep
// coast meets it (17 m at Stromboli); elsewhere it is ETOPO1 bathymetry (about
// 2 km data, negative metres). All of it is kept as it is.
//
// The grid is a local frame about the box's centre: metres per degree east and
// north come from the WGS84 ellipsoid at the centre's latitude, which suits a
// box of tens of kilometres. Each sample is read at its Web Mercator place
// through a cubic B-spline over the 4 × 4 pixels about it: where samples are
// finer than pixels the ground keeps a continuous slope and curvature (a
// bilinear reading leaves a facet per pixel), and no sample leaves the range
// of the pixels it reads. The price is a summit one pixel wide rounded by up
// to a metre.
//
// Tiles are kept in $ORIGIN_ENGINE_CACHE/terrain-tiles/terrarium/<z>/<x>/<y>.png
// (default ~/.cache/origin-engine), so a rerun reads no network.
//
// The data's licence is its attribution, required wherever the terrain is
// shown or shipped, "in a place that is reasonable to the medium". The text,
// verbatim from https://github.com/tilezen/joerd/blob/master/docs/attribution.md
// ("Required attribution when using Mapzen's hosted service", which is the
// page's "Required attribution" with the line "* Mapzen" before it):
//
//   * Mapzen
//   * ArcticDEM terrain data DEM(s) were created from DigitalGlobe, Inc., imagery and
//     funded under National Science Foundation awards 1043681, 1559691, and 1542736;
//   * Australia terrain data © Commonwealth of Australia (Geoscience Australia) 2017;
//   * Austria terrain data © offene Daten Österreichs – Digitales Geländemodell (DGM)
//     Österreich;
//   * Canada terrain data contains information licensed under the Open Government
//     Licence – Canada;
//   * Europe terrain data produced using Copernicus data and information funded by the
//     European Union - EU-DEM layers;
//   * Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration
//   * Mexico terrain data source: INEGI, Continental relief, 2016;
//   * New Zealand terrain data Copyright 2011 Crown copyright (c) Land Information New
//     Zealand and the New Zealand Government (All rights reserved);
//   * Norway terrain data © Kartverket;
//   * United Kingdom terrain data © Environment Agency copyright and/or database right
//     2015. All rights reserved;
//   * United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data
//     courtesy of the U.S. Geological Survey.
//
// The registry asks to be cited as "Terrain Tiles was accessed on DATE from
// https://registry.opendata.aws/terrain-tiles."; the JSON's citation carries
// the day the newest tile used was downloaded.
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, join, relative, resolve } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { decodePng } from "../packages/engine/src/node/png.ts";

const SOURCE = "Terrain Tiles (Mapzen/Tilezen, Registry of Open Data on AWS)";
const REGISTRY = "https://registry.opendata.aws/terrain-tiles";
const TILES = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png";
const ATTRIBUTION_URL = "https://github.com/tilezen/joerd/blob/master/docs/attribution.md";
const ATTRIBUTION = [
  "* Mapzen",
  "* ArcticDEM terrain data DEM(s) were created from DigitalGlobe, Inc., imagery and",
  "  funded under National Science Foundation awards 1043681, 1559691, and 1542736;",
  "* Australia terrain data © Commonwealth of Australia (Geoscience Australia) 2017;",
  "* Austria terrain data © offene Daten Österreichs – Digitales Geländemodell (DGM)",
  "  Österreich;",
  "* Canada terrain data contains information licensed under the Open Government",
  "  Licence – Canada;",
  "* Europe terrain data produced using Copernicus data and information funded by the",
  "  European Union - EU-DEM layers;",
  "* Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration",
  "* Mexico terrain data source: INEGI, Continental relief, 2016;",
  "* New Zealand terrain data Copyright 2011 Crown copyright (c) Land Information New",
  "  Zealand and the New Zealand Government (All rights reserved);",
  "* Norway terrain data © Kartverket;",
  "* United Kingdom terrain data © Environment Agency copyright and/or database right",
  "  2015. All rights reserved;",
  "* United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data",
  "  courtesy of the U.S. Geological Survey.",
].join("\n");

const CACHE = join(process.env.ORIGIN_ENGINE_CACHE || join(homedir(), ".cache", "origin-engine"), "terrain-tiles", "terrarium");
const TILE = 256;
const MAX_ZOOM = 15;
/** Web Mercator's edge. */
const MAX_LATITUDE = 85;
/** The tiles one run holds decoded (a quarter of a megabyte each): what --samples 4097 needs at its automatic zoom. */
const MAX_TILES = 1200;
const PARALLEL = 8;
/** WGS84's semi-major axis (Web Mercator's sphere) and its eccentricity squared. */
const RADIUS = 6378137;
const E2 = 0.00669437999014;
const RAD = Math.PI / 180;
const USAGE = "bun scripts/terrain-dem.ts fetch --bbox <west,south,east,north> --samples <columns> --out <file.png> [--zoom <z>] [--horizontal <k>] [--vertical <k>]";

function fail(message: string): never {
  console.error(`terrain-dem: ${message}`);
  process.exit(1);
}
const shown = (path: string) => (relative(process.cwd(), path).startsWith("..") ? path : relative(process.cwd(), path) || ".");
const metres = (v: number) => Math.round(v * 1000) / 1000;
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** A tile's elevations in metres, rows from the north, `null` when the bytes are not a Terrarium tile. */
function elevations(bytes: Uint8Array): Float32Array | null {
  try {
    const { width, height, rgba } = decodePng(bytes);
    if (width !== TILE || height !== TILE) return null;
    const out = new Float32Array(TILE * TILE);
    for (let i = 0; i < out.length; i++) out[i] = rgba[i * 4]! * 256 + rgba[i * 4 + 1]! + rgba[i * 4 + 2]! / 256 - 32768;
    return out;
  } catch {
    return null;
  }
}

/** The bytes at `url`, asked again when the network or the service fails. */
async function download(url: string): Promise<Uint8Array> {
  let last = "";
  for (let attempt = 0; attempt < 4; attempt++) {
    if (attempt) await new Promise((done) => setTimeout(done, 400 * 2 ** attempt));
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(30_000) });
      if (response.ok) return new Uint8Array(await response.arrayBuffer());
      last = `answered ${response.status}`;
      if (response.status < 500 && response.status !== 429) break;
    } catch (e) {
      last = String((e as Error).message ?? e);
    }
  }
  fail(`${url}: ${last}`);
}

/** One tile from the cache, else from the service; the cache keeps what was fetched. */
async function tile(z: number, x: number, y: number): Promise<{ heights: Float32Array; fetched: boolean; downloaded: Date }> {
  const path = join(CACHE, String(z), String(x), `${y}.png`);
  if (existsSync(path)) {
    const heights = elevations(readFileSync(path));
    if (heights) return { heights, fetched: false, downloaded: statSync(path).mtime };
  }
  const url = TILES.replace("{z}", String(z)).replace("{x}", String(x)).replace("{y}", String(y));
  const bytes = await download(url);
  const heights = elevations(bytes) ?? fail(`${url} is not a ${TILE} px 8-bit RGB PNG`);
  try {
    mkdirSync(dirname(path), { recursive: true });
    const part = `${path}.${randomBytes(6).toString("hex")}.part`;
    writeFileSync(part, bytes);
    renameSync(part, path);
  } catch { /* an unwritable cache only costs the next fetch */ }
  return { heights, fetched: true, downloaded: new Date() };
}

function chunk(type: string, data: Uint8Array): Buffer {
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length, 0);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
}

/** A 16-bit greyscale PNG, rows filtered with Up (a height differs little from the one north of it). */
function encodeGrey16(width: number, height: number, values: Uint16Array): Buffer {
  const stride = width * 2;
  const raw = new Uint8Array((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    const row = y * (stride + 1);
    raw[row] = 2;
    for (let x = 0; x < width; x++) {
      const v = values[y * width + x]!;
      const up = y > 0 ? values[(y - 1) * width + x]! : 0;
      raw[row + 1 + x * 2] = ((v >> 8) - (up >> 8)) & 255;
      raw[row + 2 + x * 2] = ((v & 255) - (up & 255)) & 255;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr.set([16, 0, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw, { level: 9 })), chunk("IEND", new Uint8Array(0))]);
}

const [command, ...rest] = process.argv.slice(2);
if (command !== "fetch") fail(`usage: ${USAGE}`);
const options = new Map<string, string>();
for (let i = 0; i < rest.length; i += 2) {
  const [name, value] = [rest[i]!, rest[i + 1]];
  if (!["--bbox", "--samples", "--out", "--zoom", "--horizontal", "--vertical"].includes(name) || value === undefined || options.has(name)) fail(`${name}: expected ${USAGE}`);
  options.set(name, value);
}
const needed = (name: string) => options.get(name) ?? fail(`${name} is missing: ${USAGE}`);
const factor = (name: string) => {
  const v = Number(options.get(name) ?? 1);
  return Number.isFinite(v) && v > 0 ? v : fail(`${name} is a positive number, not ${options.get(name)}`);
};

const bbox = needed("--bbox").split(",").map(Number);
const [west, south, east, north] = bbox as [number, number, number, number];
if (bbox.length !== 4 || bbox.some((v) => !Number.isFinite(v)) || west < -180 || east > 180 || west >= east || south < -MAX_LATITUDE || north > MAX_LATITUDE || south >= north) {
  fail(`--bbox is west,south,east,north in degrees with west < east and south < north, within ±${MAX_LATITUDE}° of latitude, not ${needed("--bbox")}`);
}
const columns = Number(needed("--samples"));
if (!Number.isSafeInteger(columns) || columns < 2) fail(`--samples is a whole number of columns, 2 or more, not ${needed("--samples")}`);
const out = resolve(needed("--out"));
const module = out.toLowerCase().endsWith(".ts");
if (!module && !out.toLowerCase().endsWith(".png")) fail(`--out is a .png or .ts file, not ${needed("--out")}`);
const horizontal = factor("--horizontal");
const vertical = factor("--vertical");

// The box on the ground, from the ellipsoid's radii of curvature at its centre.
const latitude = ((south + north) / 2) * RAD;
const flattening = 1 - E2 * Math.sin(latitude) ** 2;
const width = (east - west) * RAD * (RADIUS / Math.sqrt(flattening)) * Math.cos(latitude);
const depth = (north - south) * RAD * ((RADIUS * (1 - E2)) / flattening ** 1.5);
const rows = Math.max(2, Math.round(depth / (width / (columns - 1))) + 1);
const spacing = [width / (columns - 1), depth / (rows - 1)] as const;

/** A tile pixel on the ground at the box's centre. */
const resolution = (z: number) => (Math.cos(latitude) * 2 * Math.PI * RADIUS) / (TILE * 2 ** z);
const wanted = Math.ceil(Math.log2(resolution(0) / Math.min(...spacing)));
const zoom = options.has("--zoom") ? Number(options.get("--zoom")) : clamp(wanted, 0, MAX_ZOOM);
if (!Number.isInteger(zoom) || zoom < 0 || zoom > MAX_ZOOM) fail(`--zoom is 0..${MAX_ZOOM}, not ${options.get("--zoom")}`);

// Each column's and row's place among the world's pixel centres at this zoom.
const world = TILE * 2 ** zoom;
const px = Float64Array.from({ length: columns }, (_, c) => clamp(((west + (c / (columns - 1)) * (east - west) + 180) / 360) * world - 0.5, 0, world - 1));
const py = Float64Array.from({ length: rows }, (_, r) => {
  const lat = (north - (r / (rows - 1)) * (north - south)) * RAD;
  return clamp(((1 - Math.asinh(Math.tan(lat)) / Math.PI) / 2) * world - 0.5, 0, world - 1);
});
// A sample reads the four pixels each way about its place.
const [tx0, ty0] = [Math.floor(Math.max(0, Math.floor(px[0]!) - 1) / TILE), Math.floor(Math.max(0, Math.floor(py[0]!) - 1) / TILE)];
const [tx1, ty1] = [Math.floor(Math.min(world - 1, Math.floor(px[columns - 1]!) + 2) / TILE), Math.floor(Math.min(world - 1, Math.floor(py[rows - 1]!) + 2) / TILE)];
const wanting: [number, number][] = [];
for (let y = ty0; y <= ty1; y++) for (let x = tx0; x <= tx1; x++) wanting.push([x, y]);
if (wanting.length > MAX_TILES) fail(`the box is ${wanting.length} tiles at zoom ${zoom}, more than ${MAX_TILES}: lower --zoom or shrink the box`);

// The tiles as one image.
const across = (tx1 - tx0 + 1) * TILE;
const mosaic = new Float32Array(across * (ty1 - ty0 + 1) * TILE);
let fetched = 0;
let accessed = new Date(0);
let next = 0;
await Promise.all(Array.from({ length: Math.min(PARALLEL, wanting.length) }, async () => {
  while (next < wanting.length) {
    const [x, y] = wanting[next++]!;
    const got = await tile(zoom, x, y);
    if (got.fetched) fetched++;
    if (got.downloaded > accessed) accessed = got.downloaded;
    for (let row = 0; row < TILE; row++) mosaic.set(got.heights.subarray(row * TILE, (row + 1) * TILE), ((y - ty0) * TILE + row) * across + (x - tx0) * TILE);
  }
}));

/** A cubic B-spline's four taps about each place: their offsets in the mosaic along one axis and their weights. */
function taps(places: Float64Array, first: number, step: number): { at: Int32Array; weight: Float64Array } {
  const at = new Int32Array(places.length * 4);
  const weight = new Float64Array(places.length * 4);
  places.forEach((p, i) => {
    const base = Math.floor(p);
    const t = p - base;
    weight.set([(1 - t) ** 3 / 6, (3 * t * t * t - 6 * t * t + 4) / 6, (-3 * t * t * t + 3 * t * t + 3 * t + 1) / 6, (t * t * t) / 6], i * 4);
    for (let k = 0; k < 4; k++) at[i * 4 + k] = (clamp(base - 1 + k, 0, world - 1) - first * TILE) * step;
  });
  return { at, weight };
}
const [tapX, tapY] = [taps(px, tx0, 1), taps(py, ty0, across)];
const heights = new Float32Array(columns * rows);
let [min, max] = [Infinity, -Infinity];
for (let r = 0; r < rows; r++) {
  for (let c = 0; c < columns; c++) {
    let h = 0;
    for (let j = 0; j < 4; j++) {
      const line = tapY.at[r * 4 + j]!;
      let v = 0;
      for (let i = 0; i < 4; i++) v += mosaic[line + tapX.at[c * 4 + i]!]! * tapX.weight[c * 4 + i]!;
      h += v * tapY.weight[r * 4 + j]!;
    }
    heights[r * columns + c] = h;
    if (h < min) min = h;
    if (h > max) max = h;
  }
}
if (max <= min) fail(`every sample of the box is ${metres(min)} m: there is no relief to map`);

const grey = new Uint16Array(heights.length);
for (let i = 0; i < grey.length; i++) grey[i] = Math.round(((heights[i]! - min) / (max - min)) * 65535);
const day = accessed.toISOString().slice(0, 10);
const described = {
  heightmap: basename(out),
  columns,
  rows,
  size: [metres(width * horizontal), metres(depth * horizontal)],
  height: [metres(min * vertical), metres(max * vertical)],
  spacing: spacing.map((s) => metres(s * horizontal)),
  horizontal,
  vertical,
  bbox,
  zoom,
  tiles: wanting.length,
  source: { name: SOURCE, url: `${REGISTRY}/`, tiles: TILES, accessed: day, citation: `Terrain Tiles was accessed on ${day} from ${REGISTRY}.` },
  attribution: { text: ATTRIBUTION, url: ATTRIBUTION_URL },
};
const json = `${out.slice(0, -4)}.json`;
mkdirSync(dirname(out), { recursive: true });
if (module) {
  const { heightmap: _, columns: __, rows: ___, size, ...credit } = described;
  const centimetres = Array.from(heights, (h) => Math.round(h * vertical * 100));
  writeFileSync(out, [
    `// Real elevation, not generated: ${SOURCE}, by scripts/terrain-dem.ts`,
    `//   ${["fetch", ...rest].join(" ")}`,
    "// The data's licence is its attribution (credit.attribution), required wherever the terrain is shown or shipped.",
    `export const columns = ${columns};`,
    `export const rows = ${rows};`,
    "/** Metres, east-west then north-south. */",
    `export const size = ${JSON.stringify(size)} as const;`,
    "/** Row-major metres, rows from the north (-z), each from the west (-x). */",
    `export const heights = Float32Array.from([${centimetres.join(",")}], (cm) => cm / 100);`,
    `export const credit = ${JSON.stringify(credit, null, 2)} as const;`,
    "",
  ].join("\n"));
} else {
  writeFileSync(out, encodeGrey16(columns, rows, grey));
  writeFileSync(json, `${JSON.stringify(described, null, 2)}\n`);
}

const km = (v: number) => (v / 1000).toFixed(2);
const scaled = (k: number, what: string) => (k === 1 ? "" : ` (the real ${what} × ${k})`);
console.log([
  `terrain-dem: ${shown(out)}, ${columns} × ${rows} samples, ${module ? "a heightfield module" : "16-bit grey"}; row 0 is north, column 0 is west`,
  `  box       ${bbox.join(",")}, ${km(width)} × ${km(depth)} km on the ground`,
  `  size      ${described.size.join(" × ")} m, east-west × north-south${scaled(horizontal, "ground")}`,
  `  height    ${described.height.join(" .. ")} m${scaled(vertical, "heights")}; real ${metres(min)} .. ${metres(max)} m, ${((max - min) / 65535).toFixed(3)} m a grey level`,
  `  spacing   ${described.spacing.join(" × ")} m${scaled(horizontal, "ground")}`,
  `  zoom      ${zoom}, a tile pixel is ${resolution(zoom).toFixed(2)} m here${options.has("--zoom") || wanted <= MAX_ZOOM ? "" : `: the service's finest, coarser than the ${Math.min(...spacing).toFixed(2)} m samples`}`,
  `  tiles     ${wanting.length}: ${fetched} fetched, ${wanting.length - fetched} from ${CACHE}`,
  `  credit    ${shown(module ? out : json)} holds the required attribution (${ATTRIBUTION_URL})`,
].join("\n"));
