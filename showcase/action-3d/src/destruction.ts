// Breakable crates at the courtyard's corners (og.destruction, cooked from
// content/models/crate.ts's fracture block). The knight's sword splits the
// boards where it lands; a breaking crate is loud enough for the revenant to
// hear (og.ai.noise), and the navmesh forgets it once it is down.
import { defineResource, defineSystem, MATERIAL_WOOD, og, u32, type Entity, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { LAYER_PROPS, SURFACE_WOOD } from "./courtyard.ts";
import { must } from "./must.ts";

/** The crates (x, z, heading), each beside a corner's barrel. */
export const CRATES: readonly (readonly [number, number, number])[] = [[-9.3, -10.2, 0.28], [9.3, -10.2, -0.35], [-9.4, 10, 0.77], [9.4, 10, -0.84]];

/** Crates broken, blows on crates and their chunks, and which crates are down (a bit each). */
export const Crates = defineResource("Crates", { broken: u32(0), struck: u32(0), down: u32(0) });

/** The navmesh obstacle id of crate i. */
const obstacle = (i: number) => 100 + i;

function navMesh(world: World) {
  const r = world.find("revenant-0");
  return r === null ? null : must(world.get(r, og.NavAgent)).nav;
}

export function startCrates(world: World): void {
  const crate = must(og.load.gltf(world, "base/models/crate"));
  const wood = must(og.destruction.material(world, MATERIAL_WOOD));
  const splinters = must(og.load.emitter(world, "base/vfx/cinematic-realism/emitters/splinters"));
  const dust = must(og.load.emitter(world, "base/vfx/cinematic-realism/emitters/wood-dust"));
  const chips = must(og.load.vfx(world, "base/vfx/cinematic-realism/impact-wood"));
  const nav = navMesh(world);
  for (const [i, [x, z, heading]] of CRATES.entries()) {
    const e = must(world.instantiate(crate, { name: `crate-${i}`, position: { x, y: 0, z }, quaternion: og.transform.fromHeading(heading) }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: 0.9, y: 0.9, z: 0.9 }, offset: { x: 0, y: 0.45, z: 0 }, layers: LAYER_PROPS, surfaceTag: SURFACE_WOOD }));
    must(world.insert(e, og.Destructible, { ...wood, hitFx: splinters, breakFx: dust, hitVfx: chips }));
    if (nav !== null) must(og.nav.setObstacle(world, nav, obstacle(i), { min: { x: x - 0.45, y: 0, z: z - 0.45 }, max: { x: x + 0.45, y: 0.9, z: z + 0.45 } }));
  }
}

function crateOf(world: World, e: Entity): Entity | null {
  if (world.has(e, og.Destructible)) return e;
  return world.has(e, og.Chunk) ? must(world.get(e, og.Chunk)).destructible : null;
}

export const CrateBreaking = defineSystem(
  "CrateBreaking",
  { reads: [og.HitEvent, og.Fractured, og.Chunk, og.Transform, og.Model], writes: [Crates, og.Destructible, og.NavAgent] },
  (_q, _time, world) => {
    const crates = must(world.resource(Crates));
    for (const hit of world.events(og.HitEvent)) {
      if (hit.hurt !== 0) continue;
      const crate = crateOf(world, hit.target);
      if (crate === null) continue;
      crates.struck += 1;
      const push = { x: -hit.normal.x * 60, y: 20, z: -hit.normal.z * 60 };
      must(og.destruction.damage(world, crate, { point: hit.point, radius: 0.6, innerRadius: 0.25, amount: 900, impulse: push }));
    }
    for (const f of world.events(og.Fractured)) {
      // A crate fractures again as its pieces split; the first break is the one that counts.
      const i = CRATES.findIndex((_, n) => world.find(`crate-${n}`) === f.entity);
      if (i < 0 || (crates.down & (1 << i)) !== 0) continue;
      crates.down |= 1 << i;
      crates.broken += 1;
      og.assert.reachable("a crate breaks");
      sound(world, "crate-break", 0.9);
      must(og.ai.noise(world, { position: f.point, loudness: 1.5, source: world.find("knight") ?? (0 as Entity) }));
      const nav = navMesh(world);
      if (nav !== null) must(og.nav.setObstacle(world, nav, obstacle(i)));
    }
  },
);

export function crateFacts(world: World) {
  const crates = must(world.resource(Crates));
  const first = world.find("crate-0");
  const info = first === null ? null : og.destruction.info(world, first);
  return { cratesBroken: crates.broken, cratesStruck: crates.struck, crate0Health: info?.ok ? Number(info.value.health.toFixed(3)) : -1 };
}
