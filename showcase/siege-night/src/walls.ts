// What stands between the horde and the bell: the gate's two leaves and the
// curtain wall's four weak bays (og.destruction over lib/plan.ts's bays). The
// crowd's grid lies over the whole field; where stone or oak stands its cells
// are shut, and where a breach has opened they open, so the flow field turns
// the whole horde through it.
import { Geometry, MATERIAL_BRICK, MATERIAL_WOOD, bool, defineResource, defineSystem, f32, list, og, u32, type Entity, Navigation, type Vector3, type World } from "@origingame/engine";
import { PASS, outside, pass } from "../lib/ground.ts";
import { BAYS, BELL, GATE, KEEP, TOWERS, TRESTLE, WALL } from "../lib/plan.ts";
import { ATTACKER, Blow } from "./blows.ts";
import { barricaded } from "./field.ts";
import { ashlar } from "./fortress.ts";
import { LAYER_RUBBLE, LAYER_WALL, SURFACE_STONE, SURFACE_WOOD } from "./layers.ts";
import { must } from "./must.ts";

export const GATE_HEALTH = 6000;
const CELL = 1;
/** The crowd's grid, over the field, the bailey and the pass as far as the camp. */
const GRID = { x: -128, z: -106, width: 170, height: 144 } as const;
export const WEAK = BAYS.filter((b) => b.weak);
/** What the wall's stone bears, in pascals: enough to stand seven metres high round a hole a boulder makes. */
const STRENGTH = 24000;
/** A broken bay goes down once no more than this many of its STONES stand, and leaves a gap this many metres to either side of its middle. */
const STONES = 161, SHAKEN = STONES - 60;
const GAP = 2.6;
/** When, in ticks after a way in opens, what has fallen in it is trodden away: under its dust, and again when the last of it has come down. */
const TRODDEN = [36, 90, 200] as const;
/** From here on in is the yard, where the bell is fought for. */
const YARD = 6;

export const Rampart = defineResource("Rampart", {
  grid: Navigation(), flow: Navigation(),
  /** The stones a fallen bay lies in, made before the fight. */
  heap: list(Geometry(), 4),
  gate: f32(GATE_HEALTH), gateDown: bool(false),
  /** Bays open, a bit each in WEAK's order, and each bay's next check (0: none). */
  open: u32(0), look: list(u32(), WEAK.length), breaches: u32(0),
  pressed: u32(0), hewn: u32(0),
  /** When a way in last opened, and whether it was the gate. */
  fellAt: u32(0), fellGate: bool(false),
  /** The horde has broken and runs. */
  lost: bool(false),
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
  for (const k of KEEP) shut(k.x - TRESTLE.x / 2, k.z - TRESTLE.z / 2, k.x + TRESTLE.x / 2, k.z + TRESTLE.z / 2);
  // Rock.
  for (let z = GRID.z; z < GRID.z + GRID.height; z++) for (let x = GRID.x; x < GRID.x + GRID.width; x++) if (outside(x + 0.5, z + 0.5) > 0 || barricaded(x + 0.5, z + 0.5, 0.35)) out[(z - GRID.z) * GRID.width + x - GRID.x] = 0;
  return out;
}

function open(world: World, x0: number, x1: number): void {
  const { grid } = must(world.resource(Rampart));
  for (let x = Math.floor(x0); x < x1; x++) for (let z = -2; z < 2; z++) must(og.nav.setCost(world, grid, x - GRID.x, z - GRID.z, 1));
}

/** Everyone makes for the bell when there is a way, else for the gate; a broken host for the pass it came by. */
function aim(world: World): void {
  const { flow, lost } = must(world.resource(Rampart));
  const targets = lost
    ? [-12, 0, 12].map((x) => ({ y: 0, ...pass(PASS.end - 4, x) }))
    : barred(world)
    ? [-2, -1, 0, 1, 2].map((x) => ({ x, y: 0, z: -2.6 }))
    : [[-3.2, 0], [3.2, 0], [0, -3.2], [0, 3.2]].map(([x, z]) => ({ x: BELL.x + x!, y: 0, z: BELL.z + z! }));
  must(og.nav.setFlowTargets(world, flow, targets));
}

export function startWalls(world: World): void {
  const r = must(world.resource(Rampart));
  r.look = WEAK.map(() => 0);
  const grid: Navigation = must(og.nav.grid(world, { width: GRID.width, height: GRID.height, cellSize: CELL, origin: { x: GRID.x, y: GRID.z }, costs: costs() }));
  r.grid = grid;
  r.flow = must(og.nav.flowField(world, { grid, targets: [{ x: 0, y: 0, z: -2.6 }] }));
  aim(world);

  const budget = must(world.resource(og.Destruction));
  // One bay's worth of stone lies about: what fell before goes under the dust of what falls next.
  budget.maxChunks = 140;
  budget.debrisLifetime = 6;
  budget.settledLifetime = 4;
  r.heap = [0, 1, 2, 3].map((seed) => must(og.render.rockGeometry(world, { size: { x: 1, y: 0.7, z: 0.8 }, seed: seed + 21, ledges: 0, chips: 18, physics: false })));
  const mortared = must(og.destruction.material(world, MATERIAL_BRICK));
  const asset = must(og.load.gltf(world, "base/models/bay"));
  const dust = must(og.load.vfx(world, "base/fx/stone-dust"));
  for (const b of WEAK) {
    const e = must(world.instantiate(asset, { name: bayName(b.id), position: { x: b.x, y: 0, z: 0 } }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: WALL.bay, y: WALL.walk, z: WALL.thick }, offset: { x: 0, y: WALL.walk / 2, z: 0 }, layers: LAYER_WALL, surfaceTag: SURFACE_STONE }));
    must(world.insert(e, og.Destructible, { ...mortared, strength: STRENGTH, breakVfx: dust }));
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
  if (r.hewn % 5 === 0) must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/oak-hit")), position: { x, y: 1.3, z: -1.65 }, quaternion: og.transform.fromHeading(Math.PI), seed: r.hewn, priority: 0 }));
  if (r.gate > 0) return;
  Object.assign(r, { gateDown: true, fellAt: world.tick, fellGate: true });
  for (const side of ["west", "east"]) {
    const leaf = world.find(`gate-${side}`);
    if (leaf === null) continue;
    must(og.destruction.damage(world, leaf, { point: { x: side === "west" ? -0.6 : 0.6, y: 1.4, z: -1.6 }, radius: 7, innerRadius: 5, amount: 9000, impulse: { x: 0, y: 300, z: 2600 } }));
  }
  open(world, -GATE.width / 2, GATE.width / 2);
  aim(world);
  must(og.camera.shake(world, 0.5));
  og.assert.reachable("the gate falls");
}

/** A boulder's or a hammer's blow on the wall. */
export function batter(world: World, at: Vector3, power: number): void {
  must(og.destruction.explode(world, { point: at, radius: 2.8 * power, innerRadius: 1.4 * power, damage: 1300 * power, impulse: 5200 * power }));
  const r = must(world.resource(Rampart));
  r.look = r.look.map((tick, i) => Math.abs(WEAK[i]!.x - at.x) <= WALL.bay / 2 + 2.8 * power ? Math.max(tick, world.tick + 20) : tick);
}

/** The middle of a shaken bay goes in, stubs and all, thrown into the yard. */
function bringDown(world: World, x: number): void {
  for (const y of [0.5, 2.4, 4.6]) for (const dx of [-1.8, 0, 1.8]) must(og.destruction.explode(world, { point: { x: x + dx, y, z: -1.7 }, radius: 2.6, innerRadius: 2, damage: 9000, impulse: 52000 }));
  must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/wall-fall")), position: { x, y: 0, z: 0 }, seed: world.tick, priority: 4 }));
  // What it was lies in heaps on both sides of the way in, broken small.
  const material = ashlar(world);
  const { heap } = must(world.resource(Rampart));
  for (let i = 0; i < 46; i++) {
    const r = (k: number) => { const v = Math.sin((i + x) * 37.7 + k * 91.3) * 43758.5; return v - Math.floor(v); };
    const side = i % 2 === 0 ? -1 : 1, size = 0.22 + 0.75 * r(1) * r(2);
    const px = x + side * (1.5 + 2.4 * Math.sqrt(r(3))), pz = -2.6 + 6.4 * r(4);
    const e = must(world.spawn({ position: { x: px, y: size * 0.2 + 0.75 * Math.max(0, (Math.abs(px - x) - 2) / 2) * (1 - Math.abs(pz) / 4.5), z: pz }, quaternion: og.transform.fromAxisAngle({ x: 0.36, y: 0.8, z: 0.48 }, r(5) * 6.28), scale: { x: size, y: size, z: size } }));
    must(world.insert(e, og.Mesh, { geometry: heap[i % 4]!, material, castShadow: size > 0.4, receiveShadow: true }));
  }
  // The hoarding behind it burns on: a way in is seen from across the field.
  for (const [dx, z, size] of [[-3.1, 0.6, 2.6], [3.1, 0.2, 2.1]] as const) {
    const e = must(world.spawn({ name: `breach-${x}/${dx}`, position: { x: x + dx, y: 0.1, z } }));
    must(world.insert(e, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/blaze")), scale: size, seed: Math.round(x + dx) + 60, startTick: world.tick, priority: 2 }));
    must(world.insert(e, og.PointLight, { color: { r: 1, g: 0.44, b: 0.14 }, intensity: 34, distance: 20, radius: 0.5 }));
  }
}

function breach(world: World, i: number): void {
  const r = must(world.resource(Rampart));
  const { x } = WEAK[i]!;
  bringDown(world, x);
  Object.assign(r, { open: r.open | (1 << i), breaches: r.breaches + 1, fellAt: world.tick, fellGate: false });
  open(world, x - GAP, x + GAP);
  aim(world);
  og.assert.reachable("the wall is breached");
}

/** What fell is trodden over like any rubble, and what fell in a way in is trodden away. */
function clear(world: World, chunks: readonly Entity[]): void {
  const r = must(world.resource(Rampart));
  const ways = [...(r.gateDown ? [{ x: 0, half: GATE.width / 2 }] : []), ...WEAK.filter((_, i) => (r.open & (1 << i)) !== 0).map((b) => ({ x: b.x, half: GAP }))];
  for (const e of chunks) {
    if (!world.alive(e)) continue;
    const m = must(og.transform.matrixWorld(world, e));
    const [x, y, z] = [m.elements[12]!, m.elements[13]!, m.elements[14]!];
    if (y < 2.6 && z > -5 && z < 7 && ways.some((w) => Math.abs(x - w.x) < w.half)) must(world.despawn(e));
    // What flew on into the yard goes under the same dust: the fight is there.
    else if (z > YARD) must(world.despawn(e));
    else if (must(world.get(e, og.Chunk)).body !== 0 && world.has(e, og.Collider)) must(world.set(e, og.Collider, { layers: LAYER_RUBBLE }));
  }
}

/** The Bellbreaker goes through bay `i`. */
export function ram(world: World, i: number): void {
  batter(world, { x: WEAK[i]!.x, y: 2.4, z: -1.2 }, 1);
  breach(world, i);
}

/** The horde turns and runs. */
export function rout(world: World): void {
  must(world.resource(Rampart)).lost = true;
  aim(world);
}

export const Breaching = defineSystem(
  "Breaching",
  { reads: [og.Fractured, og.Chunk, Blow], writes: [Rampart, og.Destruction, og.Camera], access: { write: [og.Collider, og.Destructible, og.Chunk, og.Transform, og.Vfx, og.PointLight, og.Parent, og.Mesh] }, state: "session", value: "playing" },
  (q, time, world) => {
    const r = must(world.resource(Rampart));
    if (r.fellAt > 0 && TRODDEN.some((after) => time.tick === r.fellAt + after)) {
      const chunks: Entity[] = [];
      for (const a of q.archetypes()) { for (let i = 0; i < a.count; i++) chunks.push(a.entity(i)); a.release(); }
      clear(world, chunks);
    }
    let fallen = 0;
    const shaken = new Set<Entity>();
    for (const f of world.events(og.Fractured)) {
      fallen += f.mass;
      if (f.mass > 0) shaken.add(f.entity);
    }
    if (fallen > 0) must(og.camera.shake(world, Math.min(0.55, fallen / 30000)));
    let hit = 0;
    for (const b of world.events(Blow)) {
      if ((b.side & ATTACKER) === 0 || b.y <= 0 || Math.abs(b.z) >= b.radius + WALL.thick / 2 || b.damage < 60) continue;
      for (const [i, bay] of WEAK.entries()) if (Math.abs(bay.x - b.x) <= b.radius + WALL.bay / 2) hit |= 1 << i;
    }
    const look = [...r.look];
    let due = 0;
    for (const [i, bay] of WEAK.entries()) {
      if ((r.open & (1 << i)) !== 0) continue;
      if ((hit & (1 << i)) !== 0 || (shaken.size > 0 && shaken.has(world.find(bayName(bay.id))!))) look[i] = time.tick + 25;
      if (look[i]! > 0 && time.tick >= look[i]!) {
        due |= 1 << i;
        look[i] = 0;
      }
    }
    if (hit || shaken.size || due) r.look = look;
    if (!due) return;
    // What still stands is counted, not what lies loose: fallen stone goes away.
    const standing = new Map<Entity, number>();
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const c = must(world.get(a.entity(i), og.Chunk));
        if (c.body === 0) standing.set(c.destructible, (standing.get(c.destructible) ?? 0) + 1);
      }
      a.release();
    }
    for (const [i, bay] of WEAK.entries()) {
      if ((due & (1 << i)) === 0) continue;
      const e = world.find(bayName(bay.id))!;
      if (!must(world.get(e, og.Destructible)).fractured || (standing.get(e) ?? 0) > SHAKEN) continue;
      breach(world, i);
    }
  },
);

export function wallFacts(world: World) {
  const r = must(world.resource(Rampart));
  return { gateHealth: Math.round(r.gate), gateDown: r.gateDown ? 1 : 0, breaches: r.breaches, baysOpen: r.open };
}
