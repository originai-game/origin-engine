import type { HeightmapResult, ResidentTile, TerrainDesc, TerrainStream, TileAddress, og } from "@origingame/engine";
import { calls } from "./runtime.ts";

// Adjacent heights often share an exponent and the high bits of the mantissa.
// Encode their XOR as unsigned varints; fall back to raw bits for noisy tiles.
function pack(data: HeightmapResult) {
  const { heights, ...rest } = data;
  const words = new Uint32Array(heights.buffer, heights.byteOffset, heights.length);
  const encoded = new Uint8Array(heights.byteLength);
  let n = 0, prev = 0;
  for (const word of words) {
    let diff = (word ^ prev) >>> 0;
    while (diff >= 128) {
      encoded[n++] = (diff & 127) | 128;
      diff >>>= 7;
    }
    encoded[n++] = diff;
    if (n >= encoded.length) break;
    prev = word;
  }
  const bits = n < encoded.length ? encoded.slice(0, n) : heights;
  return { rest, bits, bytes: bits.byteLength + (rest.control?.byteLength ?? 0) + (rest.holes?.byteLength ?? 0) };
}

function unpack({ rest, bits }: ReturnType<typeof pack>): HeightmapResult {
  if (bits instanceof Float32Array) return { ...rest, heights: bits };
  const words = new Uint32Array(rest.columns * rest.rows);
  let prev = 0, shift = 0, i = 0;
  for (const byte of bits) {
    prev ^= (byte & 127) << shift;
    if (byte & 128) shift += 7;
    else {
      words[i++] = prev;
      shift = 0;
    }
  }
  return { ...rest, heights: new Float32Array(words.buffer) };
}

const within = (n: number, max: number) => Number.isInteger(n) && n >= 0 && n <= max;

export function terrainStream(desc: TerrainDesc, radius: number, cacheBytes: number,
  heights?: Float32Array | null, preserve?: Float32Array | null): TerrainStream {
  const width = desc.detail?.tilesX ?? 1, depth = desc.detail?.tilesZ ?? 1;
  if (!desc.detail || !within(width - 1, 63) || !within(depth - 1, 63) || !within(radius, 63) || !within(cacheBytes, 0xffffffff)) {
    throw new RangeError("terrainStream needs tiled detail, radius 0..63 and a byte budget");
  }
  const tile = calls.procgen.terrainTile as typeof og.procgen.terrainTile;
  const live = new Map<number, ResidentTile>();
  const cache = new Map<number, ReturnType<typeof pack>>();
  let cachedBytes = 0;
  const key = ({ x, z }: TileAddress) => z * width + x;
  return {
    advance(x, z, budget) {
      if (!within(x, width - 1) || !within(z, depth - 1) || !within(budget - 1, 0xfffffffe)) {
        throw new RangeError("advance needs an in-bounds tile and a positive budget");
      }
      const missing: TileAddress[] = [];
      for (let j = Math.max(0, z - radius); j <= Math.min(depth - 1, z + radius); j++) {
        for (let i = Math.max(0, x - radius); i <= Math.min(width - 1, x + radius); i++) {
          if (!live.has(j * width + i)) missing.push({ x: i, z: j });
        }
      }
      const distance = (p: TileAddress) => (p.x - x) ** 2 + (p.z - z) ** 2;
      missing.sort((a, b) => distance(a) - distance(b));
      // Finish every fallible generation before publishing residency changes.
      const loaded = missing.slice(0, budget).map(p => {
        const old = cache.get(key(p));
        if (old) return { ...p, data: unpack(old) };
        const r = tile(desc, p.x, p.z, heights, preserve);
        if (!r.ok) throw new Error(r.reason);
        return { ...p, data: r.value };
      });
      let reused = 0;
      for (const p of loaded) {
        const id = key(p), old = cache.get(id);
        if (old) {
          cachedBytes -= old.bytes;
          cache.delete(id);
          reused++;
        }
        live.set(id, p);
      }
      const released: TileAddress[] = [];
      for (const [id, p] of live) {
        if (Math.abs(p.x - x) <= radius && Math.abs(p.z - z) <= radius) continue;
        live.delete(id);
        released.push({ x: p.x, z: p.z });
        if (!cacheBytes || p.data.heights.length > cacheBytes) continue;
        const entry = pack(p.data);
        if (entry.bytes > cacheBytes) continue;
        cache.set(id, entry);
        cachedBytes += entry.bytes;
        while (cachedBytes > cacheBytes) {
          const oldest = cache.keys().next().value!;
          cachedBytes -= cache.get(oldest)!.bytes;
          cache.delete(oldest);
        }
      }
      return { loaded, released, reused, cachedBytes, pending: missing.length - loaded.length };
    },
  };
}
