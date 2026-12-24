// A walk over a small tiled world about its zero, its tiles mounted as entities as
// og.terrain.streamTiles answers them (terrain-stream.test.ts). Run as
// `bun tile-walk.ts <ticks>` it prints the world's hash after each tick.
import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { TerrainStreamDesc, TileAddress } from "@origingame/engine";
import { createEngine, loadNativeHost, native } from "../../src/node/index.ts";
import type { Engine } from "../../src/node/index.ts";
import type { GameToken } from "../../src/runtime.ts";

loadNativeHost();

export const terrain = { columns: 17, rows: 17, size: { x: 64, y: 48 }, noise: { minHeight: -5, maxHeight: 8 },
  stages: [{ kind: "erosion", iterations: 20 }], detail: { tilesX: 4, tilesZ: 3, firstX: -1, firstZ: -1, samples: 33 } } as const;
export const desc = { terrain, halo: 3, radius: 1, delayTicks: 4 } satisfies TerrainStreamDesc;

export function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const TileWalk = defineResource("TileWalk", { at: u32(0) });

/** Along the world's middle row, a column every 12 ticks. */
const TileMount = defineSystem("TileMount", { writes: [TileWalk, og.Transform] }, (_q, _time, world) => {
  const walk = must(world.resource(TileWalk));
  walk.at++;
  const resident: TileAddress[] = [];
  for (let z = -1; z < 2; z++) for (let x = -1; x < 3; x++) if (world.find(`tile-${x},${z}`) !== null) resident.push({ x, z });
  const got = must(og.terrain.streamTiles(world, must(og.terrain.stream(world, desc)), resident, [{ x: Math.min(2, Math.floor(walk.at / 12) - 1), z: 0 }], 2));
  for (const t of got.loaded) must(world.spawn({ name: `tile-${t.x},${t.z}`, position: { x: t.x, y: t.data.minHeight, z: t.z } }));
  for (const t of got.released) world.despawn(world.find(`tile-${t.x},${t.z}`)!);
});
const game = og.game({ tick: 60, seed: 1, systems: [TileMount], resources: [TileWalk] });

export function start(kind: "display" | "scripted", token: unknown = game): Engine {
  const e = must(createEngine(token as GameToken));
  native().og_node_frame_kind(e.id, kind);
  return e;
}

export const hashes = (e: Engine, ticks: number) => Array.from({ length: ticks }, () => {
  must(e.advance(1));
  return e.hash();
});

if (import.meta.main) {
  const e = start("scripted");
  process.stdout.write(JSON.stringify(hashes(e, Number(process.argv[2]))));
  e.destroy();
}
