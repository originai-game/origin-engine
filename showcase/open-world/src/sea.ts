import { defineResource, defineSystem, f32, og, u32, type World } from "@origingame/engine";
import { ISLAND_SIZE, SEA_LEVEL } from "../lib/landmarks.ts";
import { groundAt, Island } from "./island.ts";

/** Driftwood floating off the beaches. */
const DRIFTWOOD = 8;

/** The sea's splashes, its driftwood, and how deep the explorer stands in it. */
export const Tides = defineResource("Tides", { splashes: u32(0), driftwood: u32(0), explorerDepth: f32(0) });

/** The sea round the island (its seabed the island's terrain), the island's rivers and lakes, and driftwood afloat off its shore. */
export function startSea(world: World): void {
  const island = world.resource(Island);
  const sea = world.spawn({ name: "sea", position: { x: 0, y: SEA_LEVEL, z: 0 } });
  if (!sea.ok || !island.ok) return;
  world.insert(sea.value, og.Water, { medium: "coastal", foamAmount: 0.7, caustics: 0.6 });
  world.insert(sea.value, og.Sea, { endless: true, seabed: island.value.terrain, choppiness: 0.45, shoreWaves: 0.8 });
  // The rivers and lakes the island's water stage carved; the endless sea above stands for its sea.
  const inland = world.spawn({ name: "island/rivers" });
  if (inland.ok) world.insert(inland.value, og.TerrainWater, { terrain: island.value.terrain, riverMedium: "river", lakeMedium: "lake" });

  // Logs where the ground lies a little under the sea: the island's shallows.
  const spots = og.procgen.poissonDisk({ seed: 17, width: ISLAND_SIZE, height: ISLAND_SIZE, radius: 18, maxPoints: 400 });
  const log = og.render.cylinderGeometry(world, { radiusTop: 0.18, radiusBottom: 0.22, height: 2.6 });
  const bark = og.render.standardMaterial(world, { color: { r: 0.42, g: 0.33, b: 0.24 }, roughness: 0.95 });
  let placed = 0;
  for (const p of spots.ok ? spots.value : []) {
    if (placed >= DRIFTWOOD) break;
    const x = p.x - ISLAND_SIZE / 2;
    const z = p.y - ISLAND_SIZE / 2;
    const ground = groundAt(world, x, z);
    if (ground > SEA_LEVEL - 1.2 || ground < SEA_LEVEL - 4) continue;
    // Leave room for both ends to ride the troughs off steep banks.
    if (Math.max(groundAt(world, x - 1.3, z), groundAt(world, x + 1.3, z)) > SEA_LEVEL - 1.2) continue;
    const wood = world.spawn({ name: `driftwood-${placed}`, position: { x, y: SEA_LEVEL + 0.4, z }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, Math.PI / 2) });
    if (!wood.ok) continue;
    if (log.ok && bark.ok) world.insert(wood.value, og.Mesh, { geometry: log.value, material: bark.value });
    world.insert(wood.value, og.Collider, { shape: "cylinder", radius: 0.2, height: 2.6, density: 0.6, layers: 1 });
    world.insert(wood.value, og.RigidBody, { kind: "dynamic", linearDamping: 0.2, angularDamping: 0.4 });
    world.insert(wood.value, og.Buoyancy, { samples: 3, drag: 2, angularDrag: 2 });
    placed += 1;
  }
  const tides = world.resource(Tides);
  if (tides.ok) tides.value.driftwood = placed;
}

/** Counts what splashes into the sea and reads how deep the explorer stands in it. */
export const SeaWatch = defineSystem(
  "SeaWatch",
  { reads: [og.Splash, og.Buoyancy, og.Water, og.Sea, og.TerrainWater, og.Wind, og.Weather], writes: [Tides, og.Transform, og.Vfx] },
  (_q, _time, world) => {
    const tides = world.resource(Tides);
    if (!tides.ok) return;
    const explorer = world.find("explorer");
    for (const splash of world.events(og.Splash)) {
      tides.value.splashes += 1;
      og.assert.reachable("something splashes into the sea", { speed: splash.speed });
      if (splash.entity !== explorer || splash.speed > -2) continue;
      const spray = og.load.vfx(world, "base/fx/plunge");
      if (!spray.ok) throw new Error(spray.reason);
      const burst = og.vfx.spawn(world, {
        asset: spray.value, source: explorer, position: splash.point, scale: Math.min(1.4, -splash.speed / 8),
      });
      if (!burst.ok) throw new Error(burst.reason);
      og.assert.reachable("the explorer throws spray on entry", { speed: splash.speed });
    }
    const sea = world.find("sea");
    for (let i = 0; sea !== null && i < tides.value.driftwood; i++) {
      const wood = world.find(`driftwood-${i}`);
      const at = wood === null ? null : world.get(wood, og.Transform);
      const surface = at?.ok ? og.physics.waterHeight(world, sea, at.value.position.x, at.value.position.z) : null;
      // Driftwood floats: the waves may cast it up the beach, but it never sinks under the surface over it.
      if (at?.ok && surface?.ok) og.assert.always(at.value.position.y > surface.value - 1, "driftwood stays afloat", { y: at.value.position.y, surface: surface.value });
    }
    const at = explorer === null ? null : world.get(explorer, og.Transform);
    const water = at?.ok ? og.physics.water(world, { x: at.value.position.x, y: at.value.position.y + 0.9, z: at.value.position.z }) : null;
    tides.value.explorerDepth = water?.ok && water.value ? water.value.depth : 0;
  },
);

export function seaFacts(world: World) {
  const tides = world.resource(Tides);
  return {
    splashes: tides.ok ? tides.value.splashes : 0,
    driftwood: tides.ok ? tides.value.driftwood : 0,
    waterDepth: tides.ok ? tides.value.explorerDepth : 0,
  };
}
