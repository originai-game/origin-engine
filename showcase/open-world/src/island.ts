import { defineResource, Entity, og, str, u32, type TerrainData, type World, type WorldRoadInfo, type WorldPlotInfo } from "@origingame/engine";
import { ISLAND_SAMPLES, ISLAND_SIZE, SEA_LEVEL } from "../lib/landmarks.ts";

/** Metres between two of the island's height samples. */
export const ISLAND_SPACING = ISLAND_SIZE / (ISLAND_SAMPLES - 1);

/** The terrain entity and its cooked settlement. */
export const Island = defineResource("Island", {
  terrain: Entity(),
  semanticSites: u32(0),
  semanticRoads: u32(0),
  semanticPlots: u32(0),
  nearestSite: str(32, ""),
  biome: str(32, ""),
});

export type Settlement = { roads: readonly WorldRoadInfo[]; plots: readonly WorldPlotInfo[] };

/** The terrain the island stands on, read from its entity so a restore brings it back. */
export function islandTerrain(world: World): { entity: Entity; data: TerrainData } | null {
  const island = world.resource(Island);
  if (!island.ok || island.value.terrain === 0) return null;
  const terrain = world.get(island.value.terrain, og.Terrain);
  return terrain.ok ? { entity: island.value.terrain, data: terrain.value.data } : null;
}

/** The ground's height under world (x, z), the terrain sampled where its entity stands now. */
export function groundAt(world: World, x: number, z: number): number {
  const island = islandTerrain(world);
  if (island === null) return SEA_LEVEL;
  const at = world.get(island.entity, og.Transform);
  const origin = at.ok ? at.value.position : { x: 0, y: 0, z: 0 };
  const hit = og.terrain.sample(world, { data: island.data, origin, x, z });
  return hit.ok ? hit.value.height : SEA_LEVEL;
}

export function startIsland(world: World): Settlement {
  const info = og.terrain.load(world, "base/terrain/island");
  if (!info.ok) throw new Error(info.reason);
  const data = info.value.data;
  const entity = world.spawn({ name: "island" });
  if (!entity.ok) throw new Error(entity.reason);
  // Grass cures and ferns gather within each glade, not across a whole hillside.
  world.insert(entity.value, og.Terrain, { data, moisturePatchSize: 14, moisturePatches: 0.34 });
  world.insert(entity.value, og.Collider, { shape: "heightfield", mesh: info.value.geometry, layers: 1 });

  // The neighbouring island to the north: Stromboli at one sixteenth, real elevation data
  // (content/terrain/stromboli.ts). Its data's sea is 0 m to its edges: it stands 3 m under this sea.
  const volcano = og.terrain.load(world, "base/terrain/stromboli");
  if (!volcano.ok) throw new Error(volcano.reason);
  const neighbour = world.spawn({ name: "stromboli", position: { x: -40, y: SEA_LEVEL - 3, z: -390 } });
  if (neighbour.ok) world.insert(neighbour.value, og.Terrain, { data: volcano.value.data });

  const island = world.resource(Island);
  if (!island.ok) throw new Error(island.reason);
  island.value.terrain = entity.value;
  const sites = og.terrain.sites(world, data);
  const roads = og.terrain.roads(world, data);
  const plots = og.terrain.plots(world, data);
  if (!sites.ok) throw new Error(sites.reason);
  if (!roads.ok) throw new Error(roads.reason);
  if (!plots.ok) throw new Error(plots.reason);
  const nearest = og.terrain.nearestSite(world, data, 0, 0);
  const biome = og.terrain.biomeAt(world, data, 0, 0);
  island.value.semanticSites = sites.value.length;
  island.value.semanticRoads = roads.value.length;
  island.value.semanticPlots = plots.value.length;
  island.value.nearestSite = nearest.ok && nearest.value ? nearest.value.name : "";
  island.value.biome = biome.ok && biome.value ? biome.value.name : "";
  return { roads: roads.value, plots: plots.value };
}

export function islandFacts(world: World) {
  const island = world.resource(Island);
  const v = island.ok ? island.value : null;
  return {
    semanticSites: v?.semanticSites ?? 0,
    semanticRoads: v?.semanticRoads ?? 0,
    semanticPlots: v?.semanticPlots ?? 0,
    nearestSiteName: v?.nearestSite ?? "",
  };
}
