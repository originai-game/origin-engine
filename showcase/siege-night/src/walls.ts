// What stands between the horde and the bell: the gate's two leaves and the
// curtain wall's four weak bays (og.destruction over lib/plan.ts's bays). The
// crowd's grid lies over the whole field; where stone or oak stands its cells
// are shut, and where a breach has opened they open, so the flow field turns
// the whole horde through it.
import { MATERIAL_BRICK, MATERIAL_WOOD, bool, defineResource, defineSystem, f32, og, u32, type Entity, Navigation, type Vector3, type World } from "@origingame/engine";
import { BAYS, BELL, GATE, TOWERS, WALL } from "../lib/plan.ts";
import { ATTACKER, Blow } from "./blows.ts";
import { LAYER_WALL, SURFACE_STONE, SURFACE_WOOD } from "./layers.ts";
import { must } from "./must.ts";

export const GATE_HEALTH = 6000;
const CELL = 1;
/** The crowd's grid: x from -48, z from -110 to 38. */
const GRID = { x: -48, z: -110, width: 96, height: 148 } as const;
export const WEAK = BAYS.filter((b) => b.weak);
/** A joint's strength past any load of the wall's own. */
const STANDS = 1e12;
/** A bay goes down once this many of its hundred and forty stones hang loose, and leaves a gap this many metres to either side of its middle. */
const SHAKEN = 60;
const GAP = 2.6;

export const Rampart = defineResource("Rampart", {
  grid: Navigation(), flow: Navigation(),
  gate: f32(GATE_HEALTH), gateDown: bool(false),
  /** Bays open, a bit each in WEAK's order, and the tick to look at them again. */
  open: u32(0), look: u32(0), breaches: u32(0),
  pressed: u32(0), hewn: u32(0),
  /** When a way in last opened, and whether it was the gate. */
  fellAt: u32(0), fellGate: bool(false),
});

export const bayName = (id: string) => `bay-${id}`;

/** Whether nothing yet lets the horde in. */
export const barred = (world: World): boolean => { const r = must(world.resource(Rampart)); return !r.gateDown && r.open === 0; };

function costs(): Uint8Array {
  const out = new Uint8Array(GRID.width * GRID.height).fill(1);
  const shut = (x0: number, z0: number, x1: number, z1: number) => {
    for (let z = Math.floor(z0); z < z1; z++) for (let x = Math.floor(x0); x < x1; x++) {
      const i = x - GRID.x, j = z - GRID.z;
      if (i >= 0 && j >= 0 && i < GRID.width && j < GRID.height) out[j * GRID.width + i] = 0;
    }
  };
  shut(GRID.x, -2, GRID.x + GRID.width, 2);
  for (const t of TOWERS) shut(t.x - 4, -4, t.x + 4, 4);
  for (const s of [-1, 1]) shut(s * 7.2 - 3, -4, s * 7.2 + 3, 2);
  shut(BELL.x - 2.6, BELL.z - 2.6, BELL.x + 2.6, BELL.z + 2.6);
  // Rock on both sides, wider apart up the slope.
  for (let z = GRID.z; z < GRID.z + GRID.height; z++) for (let x = GRID.x; x < GRID.x + GRID.width; x++) if (Math.abs(x + 0.5) > 40) out[(z - GRID.z) * GRID.width + x - GRID.x] = 0;
  return out;
}

function open(world: World, x0: number, x1: number): void {
  const { grid } = must(world.resource(Rampart));
  for (let x = Math.floor(x0); x < x1; x++) for (let z = -2; z < 2; z++) must(og.nav.setCost(world, grid, x - GRID.x, z - GRID.z, 1));
}

/** Everyone makes for the bell when there is a way, else for the gate. */
function aim(world: World): void {
  const { flow } = must(world.resource(Rampart));
  const targets = barred(world)
    ? [-2, -1, 0, 1, 2].map((x) => ({ x, y: 0, z: -2.6 }))
    : [[-3.2, 0], [3.2, 0], [0, -3.2], [0, 3.2]].map(([x, z]) => ({ x: BELL.x + x!, y: 0, z: BELL.z + z! }));
  must(og.nav.setFlowTargets(world, flow, targets));
}

export function startWalls(world: World): void {
  const r = must(world.resource(Rampart));
  const grid: Navigation = must(og.nav.grid(world, { width: GRID.width, height: GRID.height, cellSize: CELL, origin: { x: GRID.x, y: GRID.z }, costs: costs() }));
  r.grid = grid;
  r.flow = must(og.nav.flowField(world, { grid, targets: [{ x: 0, y: 0, z: -2.6 }] }));
  aim(world);

  const budget = must(world.resource(og.Destruction));
  budget.maxChunks = 700;
  budget.debrisLifetime = 6;
  // No load parts these joints, so their stress need not be solved for.
  budget.stressIterations = 1;
  const brick = must(og.destruction.material(world, MATERIAL_BRICK));
  const asset = must(og.load.gltf(world, "base/models/bay"));
  const dust = must(og.load.vfx(world, "base/vfx/cinematic-realism/dust"));
  for (const b of WEAK) {
    const e = must(world.instantiate(asset, { name: bayName(b.id), position: { x: b.x, y: 0, z: 0 } }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: WALL.bay, y: WALL.walk, z: WALL.thick }, offset: { x: 0, y: WALL.walk / 2, z: 0 }, layers: LAYER_WALL, surfaceTag: SURFACE_STONE }));
    // Stones of a tonne and more stand by their weight: blows part their joints, and what nothing bears comes down.
    must(world.insert(e, og.Destructible, { ...brick, strength: STANDS, breakVfx: dust }));
  }
  const oak = must(og.destruction.material(world, MATERIAL_WOOD));
  const leaf = must(og.load.gltf(world, "base/models/gate-leaf"));
  for (const s of [-1, 1]) {
    const e = must(world.instantiate(leaf, { name: `gate-${s < 0 ? "west" : "east"}`, position: { x: (s * GATE.width) / 4, y: 0, z: -1.5 }, quaternion: og.transform.fromHeading(s < 0 ? 0 : 0) }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: GATE.width / 2, y: GATE.height, z: 0.24 }, offset: { x: 0, y: GATE.height / 2, z: 0 }, layers: LAYER_WALL, surfaceTag: SURFACE_WOOD }));
    must(world.insert(e, og.Destructible, { ...oak, impactThreshold: 1e6 }));
  }
}

/** A raider at (x, z) hews at the gate. */
export function hew(world: World, x: number, _z: number, damage: number): void {
  const r = must(world.resource(Rampart));
  if (r.gateDown) return;
  r.gate = Math.max(0, r.gate - damage);
  r.hewn += 1;
  if (r.hewn % 5 === 0) must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/impact-wood")), position: { x, y: 1.3, z: -1.65 }, quaternion: og.transform.fromHeading(Math.PI), seed: r.hewn, priority: 0 }));
  if (r.gate > 0) return;
  Object.assign(r, { gateDown: true, fellAt: world.tick, fellGate: true });
  for (const side of ["west", "east"]) {
    const leaf = world.find(`gate-${side}`);
    if (leaf !== null) must(og.destruction.damage(world, leaf, { point: { x: side === "west" ? -0.6 : 0.6, y: 1.4, z: -1.6 }, radius: 7, innerRadius: 5, amount: 9000, impulse: { x: 0, y: 300, z: 2600 } }));
  }
  open(world, -GATE.width / 2, GATE.width / 2);
  aim(world);
  must(og.camera.shake(world, 0.5));
  og.assert.reachable("the gate falls");
}

/** A boulder's or a hammer's blow on the wall. */
export function batter(world: World, at: Vector3, power: number): void {
  must(og.destruction.explode(world, { point: at, radius: 3.2 * power, innerRadius: 2 * power, damage: 380 * power, impulse: 5200 * power }));
  must(world.resource(Rampart)).look = world.tick + 20;
}

/** The middle of a shaken bay goes in, stubs and all, thrown into the yard. */
function bringDown(world: World, x: number): void {
  for (const y of [0.5, 2.4, 4.6]) for (const dx of [-1.8, 0, 1.8]) must(og.destruction.explode(world, { point: { x: x + dx, y, z: -1.7 }, radius: 2.6, innerRadius: 2, damage: 9000, impulse: 52000 }));
  must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/wall-break")), position: { x, y: 1.4, z: 0 }, scale: 1.7, seed: world.tick, priority: 4 }));
  // The hoarding behind it burns on: a way in is seen from across the field.
  for (const [dx, z, size] of [[-3.1, 0.6, 2.6], [3.1, 0.2, 2.1]] as const) {
    const e = must(world.spawn({ name: `breach-${x}/${dx}`, position: { x: x + dx, y: 0.1, z } }));
    must(world.insert(e, og.Vfx, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire")), scale: size, seed: Math.round(x + dx) + 60, startTick: world.tick, priority: 2 }));
    must(world.insert(e, og.PointLight, { color: { r: 1, g: 0.44, b: 0.14 }, intensity: 34, distance: 20, radius: 0.5 }));
  }
}

export const Breaching = defineSystem(
  "Breaching",
  { reads: [og.Fractured, og.Chunk, Blow], writes: [Rampart, og.Destruction, og.Camera], access: { read: [og.Collider], write: [og.Destructible, og.Chunk, og.Transform, og.Vfx, og.PointLight, og.Parent] }, state: "session", value: "playing" },
  (_q, time, world) => {
    const r = must(world.resource(Rampart));
    let fallen = 0;
    for (const f of world.events(og.Fractured)) fallen += f.mass;
    if (fallen > 0) {
      must(og.camera.shake(world, Math.min(0.55, fallen / 30000)));
      r.look = Math.max(r.look, time.tick + 25);
    }
    for (const b of world.events(Blow)) if ((b.side & ATTACKER) !== 0 && b.y > 0 && Math.abs(b.z) < b.radius + 1.2 && b.damage >= 60) r.look = Math.max(r.look, time.tick + 25);
    if (r.look === 0 || time.tick < r.look) return;
    r.look = 0;
    for (const [i, bay] of WEAK.entries()) {
      if ((r.open & (1 << i)) !== 0) continue;
      if (must(world.get(world.find(bayName(bay.id))!, og.Destructible)).loose < SHAKEN) continue;
      bringDown(world, bay.x);
      r.open |= 1 << i;
      Object.assign(r, { breaches: r.breaches + 1, fellAt: time.tick, fellGate: false });
      open(world, bay.x - GAP, bay.x + GAP);
      aim(world);
      og.assert.reachable("the wall is breached");
    }
  },
);

export function wallFacts(world: World) {
  const r = must(world.resource(Rampart));
  return { gateHealth: Math.round(r.gate), gateDown: r.gateDown ? 1 : 0, breaches: r.breaches, baysOpen: r.open };
}
