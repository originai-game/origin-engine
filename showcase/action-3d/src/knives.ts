// Throwing knives: three charges that come back one at a time (og.Ability),
// each knife an og.Projectile under gravity, thrown at the locked-on revenant,
// else at the nearest mark in sight ahead of the knight (og.play.candidates:
// the revenant and the warden's banners), else where the camera aims
// (og.rig.aim). A knife is thinner than a tick of its flight, so only its
// sweep meets a banner's cloth, which takes nothing and lets it fly on.
import { Geometry, Material, defineComponent, defineResource, defineSystem, f32, math, og, str, u32, type Entity, type Vector3, type World } from "@origingame/engine";
import { LAYER_PROPS, LAYER_WORLD } from "./courtyard.ts";
import { VIEW } from "./hero.ts";
import { must } from "./must.ts";

const KNIFE = { charges: 3, rechargeTicks: 300, damage: 8, speed: 22, radius: 0.03, markRange: 9, markCone: 0.6 } as const;

/** What a knife may fly at; `height` is where it aims above the entity's foot. */
export const Mark = defineComponent("Mark", { height: f32(1.2) });

/** A knife's last two poses as this system saw them: the sweep a strike reported last tick lies between them. */
const Flight = defineComponent("Flight", { lx: f32(0), ly: f32(0), lz: f32(0), bx: f32(0), by: f32(0), bz: f32(0) });

/** What carries a Mark. */
const MARKED = ["revenant-0", "war-banner-0", "war-banner-1", "war-banner-2", "war-banner-3"] as const;

/** A banner's cloth: thin, and hurt by nothing. */
const CLOTH = { width: 1.3, height: 2.6, depth: 0.02, foot: 1.1 } as const;

/**
 * Knives thrown and the one blade mesh every knife draws; the marks in range at
 * the last throw, seen and hidden, and the one it flew at; banners a knife
 * crossed, and those crossings where neither its pose before nor after touched
 * the cloth (a sweep's alone).
 */
export const Knives = defineResource("Knives", {
  thrown: u32(0),
  geometry: Geometry(),
  material: Material(),
  marksSeen: u32(0),
  marksHidden: u32(0),
  aimed: str(16, ""),
  bannerHits: u32(0),
  sweeps: u32(0),
});

export function startKnives(world: World): void {
  must(og.input.defineAction(world, { name: "throw", label: "Throw Knife", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyR" }, { control: "pad.leftBumper" }] }));
  const k = world.find("knight")!;
  const knives = must(world.spawn({ name: "knight/knives", parent: k, bare: true }));
  const r = must(world.resource(Knives));
  r.geometry = must(og.render.boxGeometry(world, { width: 0.04, height: 0.02, depth: 0.3 }));
  r.material = must(og.render.standardMaterial(world, { color: { r: 0.7, g: 0.7, b: 0.72 }, metalness: 1, roughness: 0.3 }));
  must(world.insert(knives, og.Ability, { owner: k, action: "throw", maxCharges: KNIFE.charges, charges: KNIFE.charges, rechargeTicks: KNIFE.rechargeTicks, lockTicks: 20, blockTag: "State" }));
  must(world.insert(world.find("revenant-0")!, Mark, { height: 1.3 }));
  for (const name of MARKED.slice(1)) {
    const banner = world.find(name)!;
    must(world.insert(banner, Mark, { height: CLOTH.foot + CLOTH.height / 2 }));
    must(world.insert(banner, og.HurtVolume, { shape: "box", size: { x: CLOTH.width, y: CLOTH.height, z: CLOTH.depth }, offset: { x: 0, y: CLOTH.foot + CLOTH.height / 2, z: 0 }, team: 3 }));
  }
}

/** How far `p` stands off a banner's cloth, along the cloth's normal. */
function offCloth(world: World, banner: Entity, p: Vector3): number {
  const t = must(world.get(banner, og.Transform));
  const n = og.transform.forward(t.quaternion);
  return (p.x - t.position.x) * n.x + (p.y - t.position.y) * n.y + (p.z - t.position.z) * n.z;
}

export const KnifeThrows = defineSystem(
  "KnifeThrows",
  { reads: [og.AbilityUsed, og.OrbitCamera, og.Camera, og.Input, og.HitEvent, Mark], writes: [Knives, Flight, og.Transform, og.Projectile, og.HitVolume, og.Mesh], after: ["og.combat"] },
  (_q, _time, world) => {
    const knives = must(world.resource(Knives));
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability !== world.find("knight/knives")) continue;
      const k = used.owner;
      const t = must(world.get(k, og.Transform));
      const chest = { x: t.position.x, y: t.position.y + 1.4, z: t.position.z };
      const lock = must(world.get(k, og.OrbitCamera)).lockTarget;
      let dir = og.rig.aim(world, k, VIEW, chest, og.transform.forward(t.quaternion)).dir;
      const ahead = og.transform.forward(t.quaternion);
      const marks = must(og.play.candidates(world, { from: chest, forward: ahead, range: KNIFE.markRange, with: "Mark", sight: true, filter: { mask: LAYER_WORLD } }));
      knives.marksSeen = marks.filter((m) => m.visible).length;
      knives.marksHidden = marks.length - knives.marksSeen;
      og.assert.always(marks.every((m, i) => i === 0 || m.distance >= marks[i - 1]!.distance), "marks come nearest first");
      const mark = lock !== 0 ? lock : (marks.find((m) => m.visible && m.angle < KNIFE.markCone)?.entity ?? 0);
      knives.aimed = MARKED.find((name) => world.find(name) === mark) ?? "";
      if (mark !== 0) {
        const at = must(world.get(mark, og.Transform)).position;
        const dx = at.x - chest.x;
        const dy = at.y + must(world.get(mark, Mark)).height - chest.y;
        const dz = at.z - chest.z;
        const n = Math.max(0.001, math.sqrt(dx * dx + dy * dy + dz * dz));
        dir = { x: dx / n, y: dy / n, z: dz / n };
      }
      // It leaves his hand a little way along its flight.
      const from = { x: chest.x + dir.x * 0.5, y: chest.y + dir.y * 0.5, z: chest.z + dir.z * 0.5 };
      knives.thrown += 1;
      const knife = must(world.spawn({ name: `knife-${knives.thrown}`, position: from, quaternion: og.transform.face(from, { x: from.x + dir.x, y: from.y + dir.y, z: from.z + dir.z }) }));
      must(world.insert(knife, og.Projectile, { damage: KNIFE.damage, shooter: k, pierce: 1, velocity: { x: dir.x * KNIFE.speed, y: dir.y * KNIFE.speed + 1, z: dir.z * KNIFE.speed }, gravity: 6, lifetimeTicks: 90, stopOnCollider: true }));
      must(world.insert(knife, og.HitVolume, { shape: "sphere", radius: KNIFE.radius, team: 1, active: true, colliders: LAYER_WORLD | LAYER_PROPS }));
      must(world.insert(knife, og.Mesh, { geometry: knives.geometry, material: knives.material, castShadow: true }));
      must(world.insert(knife, Flight, { lx: from.x, ly: from.y, lz: from.z, bx: from.x, by: from.y, bz: from.z }));
      og.assert.reachable("a knife is thrown");
    }
    // A banner crossed: the knife's two poses about the sweep that met it.
    for (const hit of world.events(og.HitEvent)) {
      if (!world.has(hit.target, Mark) || hit.target === world.find("revenant-0") || !world.has(hit.volume, Flight)) continue;
      knives.bannerHits += 1;
      const f = must(world.get(hit.volume, Flight));
      const [a, b] = [offCloth(world, hit.target, { x: f.bx, y: f.by, z: f.bz }), offCloth(world, hit.target, { x: f.lx, y: f.ly, z: f.lz })];
      const clear = KNIFE.radius + CLOTH.depth / 2;
      if (Math.abs(a) > clear && Math.abs(b) > clear && a * b < 0) {
        knives.sweeps += 1;
        og.assert.reachable("a knife's sweep alone meets a banner");
      }
    }
    for (let i = 1; i <= knives.thrown; i++) {
      const e = world.find(`knife-${i}`);
      if (e === null || !world.has(e, Flight)) continue;
      const [t, f] = [must(world.get(e, og.Transform)).position, must(world.get(e, Flight))];
      must(world.set(e, Flight, { lx: t.x, ly: t.y, lz: t.z, bx: f.lx, by: f.ly, bz: f.lz }));
    }
  },
);

export function knifeFacts(world: World) {
  const view = og.abilities.view(world, world.find("knight/knives")!);
  const k = must(world.resource(Knives));
  return { knives: view?.charges ?? 0, knivesThrown: k.thrown, marksSeen: k.marksSeen, marksHidden: k.marksHidden, knifeAimed: k.aimed, bannerHits: k.bannerHits, knifeSweeps: k.sweeps };
}
