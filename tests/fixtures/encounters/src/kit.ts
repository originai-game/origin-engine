// What the three encounters share, and the engine leaves to a game: the level's
// boxes, a hero who shoots, and the bodies and minds of who comes for him.
import { bool, defineComponent, defineHook, defineSystem, f32, og, u32, type Entity, type Navigation, type TableRow, type Vector3, type World } from "@origingame/engine";

export function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** What a kind is made of, beside its og.EncounterKind. */
export const Breed = defineComponent("Breed", { health: f32(20), speed: f32(3), damage: f32(5) });
/** Someone the enemies go for. */
export const Prey = defineComponent("Prey", { reach: f32(1.6) });
export const Foe = defineComponent("Foe", { damage: f32(0), next: u32(0), new: bool(true) });
export const Gun = defineComponent("Gun", { next: u32(0) });

export const WALL = 1;
/** A wall `[x, z, width, depth]`, to collide with and for the nav to go round. */
export type Wall = readonly [number, number, number, number];
export interface Level { readonly half: number; readonly walls: readonly Wall[] }
/** Its nav, which no save holds: made in start, like whatever else a level loads. */
export function bake(world: World, { half, walls }: Level): Navigation {
  return must(og.nav.build(world, {
    min: { x: -half, y: 0, z: -half }, max: { x: half, y: 3, z: half },
    blocked: walls.map(([x, z, w, d]) => ({ min: { x: x - w / 2, y: 0, z: z - d / 2 }, max: { x: x + w / 2, y: 3, z: z + d / 2 } })),
  })).mesh;
}
export function raise(world: World, { half, walls }: Level): void {
  const box = (x: number, y: number, z: number, size: Vector3) => {
    const e = must(world.spawn({ position: { x, y, z } }));
    must(world.insert(e, og.Collider, { shape: "box", size, layers: WALL }));
  };
  box(0, -0.25, 0, { x: half * 2, y: 0.5, z: half * 2 });
  for (const [x, z, w, d] of walls) box(x, 1.5, z, { x: w, y: 3, z: d });
}

export function hero(world: World, x: number, z: number): Entity {
  const e = must(world.spawn({ name: "hero", position: { x, y: 0, z } }));
  must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.35, height: 1.1, offset: { x: 0, y: 0.9, z: 0 }, layers: 2 }));
  must(world.insert(e, og.CharacterController, {}));
  must(world.insert(e, og.Health, { value: 100, max: 100 }));
  must(world.insert(e, og.Hurt, {}));
  must(world.insert(e, og.EncounterPlayer, {}));
  must(world.insert(e, og.Respawn, { lives: 2, waitTicks: 120, safeTicks: 120 }));
  must(world.insert(e, Prey, {}));
  must(world.insert(e, Gun, {}));
  must(world.insert(e, og.Container, { slots: 4, stack: "maxStack" }));
  must(world.insert(e, og.Collector, {}));
  return e;
}

/** An item on the ground, taken by walking over it. */
export function loot(world: World, item: TableRow, x: number, z: number): void {
  const e = must(world.spawn({ name: "loot", position: { x, y: 0.5, z } }));
  must(world.insert(e, og.Collider, { shape: "box", size: { x: 1, y: 1, z: 1 }, sensor: true, layers: 4 }));
  must(world.insert(e, og.ItemStack, { item, count: 1 }));
  must(world.insert(e, og.Pickup, {}));
}

/** The engine spawned an enemy: its body and its mind, by its kind. */
export const Dress = defineHook("Dress", og.EncounterMember, { on: "add", reads: [Breed, og.EncounterKind, og.EncounterSpawns], writes: [og.EncounterMember, og.Health, og.NavAgent, og.Crowd, Foe] }, (world, e) => {
  const m = must(world.get(e, og.EncounterMember));
  const breed = must(world.get(m.kind, Breed));
  must(world.insert(e, og.Health, { value: breed.health, max: breed.health }));
  must(world.insert(e, og.NavAgent, { nav: must(world.get(m.encounter, og.EncounterSpawns)).nav, speed: breed.speed, standoff: 1, faceMovement: true }));
  must(world.insert(e, og.Crowd, {}));
  must(world.insert(e, Foe, { damage: breed.damage }));
});

/** What og.combat.damage writes. */
const HARM = [og.Health, og.Hurt, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died];
const flat = (a: Vector3, b: Vector3) => Math.sqrt((a.x - b.x) ** 2 + (a.z - b.z) ** 2);
const living = (world: World, component: string) =>
  must(og.play.entitiesWith(world, component)).filter((e) => { const h = world.get(e, og.Health); return h.ok && !h.value.dead; });

/** Each goes for the nearest prey and strikes what it reaches. */
export const Minds = defineSystem("Minds", {
  queries: { foes: { write: [Foe, og.NavAgent], all: [og.Transform, og.Health] } },
  reads: [Prey], writes: HARM,
}, (q, time, world) => {
  const prey = living(world, "Prey").map((e) => ({ e, at: must(world.get(e, og.Transform)).position }));
  const blows: [Entity, Entity, number][] = [], fallen: Entity[] = [];
  for (const a of q.archetypes()) {
    const f = a.column(Foe), n = a.column(og.NavAgent), t = a.column(og.Transform).position, dead = a.column(og.Health).dead;
    for (let i = 0; i < a.count; i++) {
      if (dead[i]) { fallen.push(a.entity(i)); continue; }
      const at = { x: t[3 * i]!, y: 0, z: t[3 * i + 2]! };
      let near = prey[0], d = Infinity;
      for (const p of prey) { const far = flat(p.at, at); if (far < d) { near = p; d = far; } }
      n.seeking[i] = near ? 1 : 0;
      if (!near) continue;
      n.target.set([near.at.x, near.at.y, near.at.z], 3 * i);
      if (d < 1.6 && time.tick >= f.next[i]!) { f.next[i] = time.tick + 45; blows.push([near.e, a.entity(i), f.damage[i]!]); }
    }
    a.release();
  }
  for (const [target, source, amount] of blows) must(og.combat.damage(world, { target, source, amount }));
  for (const e of fallen) must(world.despawn(e));
});

/** What the hero can hit: the nearest in range with no wall between. */
export function aim(world: World, from: Vector3): Entity | null {
  const foes = living(world, "Foe").map((e) => { const at = must(world.get(e, og.Transform)).position; return { e, at, d: flat(at, from) }; }).filter((f) => f.d < 14).sort((a, b) => a.d - b.d);
  const eye = { x: from.x, y: 1.4, z: from.z };
  return foes.find((f) => f.d < 0.1 || must(og.physics.castRay(world, { origin: eye, direction: { x: f.at.x - from.x, y: 0, z: f.at.z - from.z }, maxDistance: f.d, filter: { mask: WALL } })) === null)?.e ?? null;
}

export const Hero = defineSystem("Hero", {
  reads: [og.Input, og.Transform, Foe],
  writes: [Gun, og.CharacterController, ...HARM],
  queries: {},
}, (_q, time, world) => {
  const e = world.find("hero");
  if (e === null) return;
  const up = !must(world.get(e, og.Health)).dead;
  const v = og.input.actionVector(world, "move");
  must(world.set(e, og.CharacterController, { move: up ? { x: v.x * 5, y: 0, z: -v.y * 5 } : { x: 0, y: 0, z: 0 } }));
  if (!up || !og.input.isActionDown(world, "fire") || time.tick < must(world.get(e, Gun)).next) return;
  const target = aim(world, must(world.get(e, og.Transform)).position);
  if (target === null) return;
  must(world.set(e, Gun, { next: time.tick + 10 }));
  must(og.combat.damage(world, { target, source: e, amount: 12 }));
});

export function controls(world: World): void {
  must(og.input.defineAction(world, { name: "move", kind: "axis2", bindings: [{ left: "KeyA", right: "KeyD", down: "KeyS", up: "KeyW" }] }));
  must(og.input.defineAction(world, { name: "fire", bindings: [{ control: "Space" }] }));
}

/** The next step of a walk to `to` over the nav, as the `move` action's value; null once there. */
export function walk(world: World, nav: Navigation, from: Vector3, to: Vector3, near: number): { x: number; y: number } | null {
  if (flat(from, to) < near) return null;
  const path = og.nav.findPath(world, { nav, from, to });
  const next = path.ok ? path.value.points.find((p) => flat(p, from) > 0.3) ?? to : to;
  const d = flat(next, from) || 1;
  return { x: (next.x - from.x) / d, y: -(next.z - from.z) / d };
}
