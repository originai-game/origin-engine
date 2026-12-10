// The grotto as the cook carves it: the island's heights from its description,
// then the same carving the game runs at start (og.procgen is the same pure
// function in the cook and on every host).
import type { TerrainVolumeResult } from "@origingame/engine";
import { procgen } from "@origingame/engine/generate";
import { ISLAND_DESC, grottoCarving } from "./grotto.ts";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export function carveGrotto(): TerrainVolumeResult {
  return must(procgen.terrainVolume(grottoCarving(must(procgen.heightmap(ISLAND_DESC)).heights)));
}
