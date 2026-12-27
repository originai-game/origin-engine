// Stone in the air. The horde's mangonels batter the weak bays and, now and
// then, the ground the captain stands on; his signal (KeyE) brings the
// keep's own trebuchets down where he looks. A burning boulder flies its arc
// from the tick it is loosed, a ring marks where it comes down, and it lands
// as a Blow, on the wall as og.destruction.
import { defineComponent, defineResource, defineSystem, f32, math, og, u32, quat, Vector3, type World } from "@origingame/engine";
import { groundHeight, pass } from "../lib/ground.ts";
import { BAYS, BELL, KEEP } from "../lib/plan.ts";
import { AXLE, beam, trestle } from "../lib/timber.ts";
import { ATTACKER, Blow, DEFENDER, Stand, landed, strike, warn } from "./blows.ts";
import { Captain_ } from "./captain.ts";
import { solid } from "./field.ts";
import { wood } from "./fortress.ts";
import { sight } from "./garrison.ts";
import { harmCaptain } from "./harm.ts";
import { LAYER_WORLD, SURFACE_WOOD } from "./layers.ts";
import { must } from "./must.ts";
import { Rampart, batter } from "./walls.ts";
import { Warlord } from "./warlord.ts";

const WEAK = BAYS.filter((b) => b.weak);
/** Where the mangonels stand, up the slope. */
export const POSTS = [pass(74, -17), pass(80, 1), pass(73, 18)] as const;
const OUTWARD = { x: pass(1, 0).x - pass(0, 0).x, z: pass(1, 0).z - pass(0, 0).z };
export const MANGONEL_HEALTH = 220;
/** How long the keep's trebuchets take to swing their beams over and to wind them back. */
const THROW = { swing: 34, back: 400 } as const;
/** The beam's lean at rest and thrown, about +x. */
const REST = 0.62, OVER = -2.05;
export const BARRAGE = { recharge: 720, stones: 3, flight: 100, apart: 14, radius: 3.7, damage: 160 } as const;

const THEIRS = { radius: 3.4, damage: 45 } as const;

export const Boulder = defineComponent("Boulder", {
  from: Vector3(), to: Vector3(),
  loosed: u32(0), flight: u32(1), arc: f32(12), side: u32(ATTACKER),
  /** What it is thrown at: 0 the ground, 1 a bay of the wall. */
  wall: u32(0),
  /** How wide it strikes, and how hard. */
  radius: f32(3.4), damage: f32(45),
});
export const Mangonel = defineComponent("Mangonel", { hp: f32(MANGONEL_HEALTH), next: u32(0), shots: u32(0), kick: f32(0), seed: u32(0) });
export const Engines = defineResource("Engines", { loosed: u32(0), landed: u32(0), barrages: u32(0), wrecked: u32(0), thrown: u32(0), aimX: f32(0), aimZ: f32(-20) });

const mangonelName = (i: number) => `mangonel-${i}`;

export function startEngines(world: World): void {
  must(og.input.defineAction(world, { name: "barrage", label: "Trebuchets", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyE" }, { control: "pad.leftBumper" }] }));
  const k = world.find("captain")!;
  const a = must(world.spawn({ name: "captain/barrage", parent: k, bare: true }));
  must(world.insert(a, og.Ability, { owner: k, action: "barrage", maxCharges: 1, charges: 1, rechargeTicks: BARRAGE.recharge, blockTag: "State" }));
  startRock(world);
  const oak = wood(world, { r: 0.17, g: 0.11, b: 0.065 });
  const frame = solid(world, trestle()), arm = solid(world, beam());
  for (const [i, p] of KEEP.entries()) {
    const t = must(world.spawn({ name: `trebuchet-${i}`, position: { x: p.x, y: 0, z: p.z } }));
    must(world.insert(t, og.Mesh, { geometry: frame, material: oak, castShadow: true, receiveShadow: true }));
    must(world.insert(t, og.Collider, { shape: "trimesh", mesh: frame, layers: LAYER_WORLD, surfaceTag: SURFACE_WOOD }));
    const b = must(world.spawn({ name: `trebuchet-${i}/beam`, parent: t, position: { x: 0, y: AXLE, z: 0 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, REST) }));
    must(world.insert(b, og.Mesh, { geometry: arm, material: oak, castShadow: true, receiveShadow: true }));
  }
  const model = must(og.load.gltf(world, "base/models/mangonel"));
  const flame = must(og.load.vfx(world, "base/fx/blaze"));
  for (const [i, p] of POSTS.entries()) {
    const y = groundHeight(p.x, p.z);
    const e = must(world.instantiate(model, { name: mangonelName(i), position: { x: p.x, y, z: p.z }, quaternion: og.transform.fromHeading(math.atan2(-p.x, -p.z)) }));
    must(world.insert(e, Mangonel, { seed: i }));
    const fire = must(world.spawn({ name: `${mangonelName(i)}/fire`, position: { x: p.x + 3, y: groundHeight(p.x + 3, p.z + 1), z: p.z + 1 } }));
    must(world.insert(fire, og.Vfx, { asset: flame, scale: 1.3, seed: 40 + i, startTick: world.tick }));
    must(world.insert(fire, og.PointLight, { color: { r: 1, g: 0.45, b: 0.14 }, intensity: 40, distance: 26, radius: 0.4 }));
  }
}

/** The boulder every stone thrown is drawn as, kept out of sight under the ground. */
function startRock(world: World): void {
  const e = must(world.spawn({ name: "boulder-pattern", position: { x: 0, y: -50, z: 0 } }));
  const geometry = must(og.render.rockGeometry(world, { size: { x: 1.1, y: 1, z: 1.05 }, seed: 6, ledges: 0, chips: 14, physics: false }));
  const material = must(og.render.standardMaterial(world, { color: { r: 0.12, g: 0.09, b: 0.075 }, roughness: 0.9, emissive: { r: 1, g: 0.2, b: 0.02 }, emissiveIntensity: 0.01 }));
  must(world.insert(e, og.Mesh, { geometry, material, castShadow: true }));
}

export function loose(world: World, from: Vector3, to: Vector3, desc: { side: number; flight: number; arc: number; wall?: boolean; radius: number; damage: number }): void {
  const engines = must(world.resource(Engines));
  const { geometry, material } = must(world.get(world.find("boulder-pattern")!, og.Mesh));
  const e = must(world.spawn({ name: `boulder-${engines.loosed}`, position: from }));
  must(world.insert(e, og.Mesh, { geometry, material, castShadow: true }));
  must(world.insert(e, Boulder, { from, to, loosed: world.tick, flight: desc.flight, arc: desc.arc, side: desc.side, wall: desc.wall ? 1 : 0, radius: desc.radius, damage: desc.damage }));
  must(world.insert(e, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/stone-fire")), seed: engines.loosed, priority: 2, startTick: world.tick }));
  engines.loosed += 1;
  if (desc.wall) return;
  const under = { x: to.x, y: groundHeight(to.x, to.z), z: to.z };
  if (desc.side === ATTACKER) warn(world, "base/fx/mark-theirs", under, desc.flight, engines.loosed);
  else must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/mark-ours")), position: under, seed: engines.loosed, priority: 3 }));
}

/** The keep's great stone number `i`, from one of its trebuchets to (x, z), its beams going over with it. */
export function fling(world: World, i: number, x: number, z: number, desc: { flight: number; arc: number; radius: number; damage: number }): void {
  const from = KEEP[i % 2]!;
  must(world.resource(Engines)).thrown = world.tick;
  loose(world, { x: from.x, y: 13.5, z: from.z - 1 }, { x, y: groundHeight(x, z), z }, { side: DEFENDER, ...desc });
}

export const Siegecraft = defineSystem(
  "Siegecraft",
  {
    reads: [og.AbilityUsed, og.Camera, og.Time],
    writes: [Blow, Stand, Captain_, og.Health, og.Hurt, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died, Boulder, Mangonel, Engines, Rampart, og.Transform, og.Mesh, og.Vfx, og.Parent, og.Destruction, og.Destructible, og.Chunk],
    access: { read: [Warlord] },
    after: ["Captain"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    if (time.scaledDt === 0) return;
    const engines = must(world.resource(Engines));
    const wall = must(world.resource(Rampart));
    const tick = time.tick;
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability !== world.find("captain/barrage")) continue;
      const at = sight(world);
      Object.assign(engines, { aimX: at.x, aimZ: at.z, barrages: engines.barrages + 1 });
      engines.thrown = tick;
      for (let i = 0; i < BARRAGE.stones; i++) {
        const a = i * 2.4 + engines.barrages, r = i === 0 ? 0 : 3.4;
        const x = at.x + math.cos(a) * r, z = at.z + math.sin(a) * r;
        loose(world, { x: KEEP[i % 2]!.x, y: 13.5, z: KEEP[i % 2]!.z - 1 }, { x, y: groundHeight(x, z), z }, { side: DEFENDER, flight: BARRAGE.flight + i * BARRAGE.apart, arc: 17, radius: BARRAGE.radius, damage: BARRAGE.damage });
      }
      og.assert.reachable("the trebuchets answer the signal");
    }

    // The beams go over in half a second and are wound back slowly.
    if (engines.thrown > 0) for (const i of KEEP.keys()) {
      const u = tick - engines.thrown;
      const over = u < THROW.swing ? (u / THROW.swing) ** 2 : Math.max(0, 1 - (u - THROW.swing - 40) / THROW.back);
      must(world.set(world.find(`trebuchet-${i}/beam`)!, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, REST + (OVER - REST) * Math.min(1, over)) }));
    }

    const blows = [...world.events(Blow)].filter((b) => (b.side & DEFENDER) !== 0);
    for (const e of must(og.play.entitiesWith(world, "Mangonel"))) {
      const now = { ...must(world.get(e, Mangonel)) };
      if (now.hp <= 0) continue;
      const t = must(world.get(e, og.Transform));
      const post = POSTS[now.seed]!;
      for (const b of blows) now.hp -= b.damage * landed(b, post.x, post.z, 1.8);
      if (now.hp <= 0) {
        engines.wrecked += 1;
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/stone-land")), position: t.position, seed: tick, priority: 3 }));
        must(world.set(e, og.Transform, { quaternion: quat.multiply(t.quaternion, og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, 0.32)), position: { x: post.x, y: t.position.y - 0.35, z: post.z } }));
        og.assert.reachable("a mangonel is wrecked");
      } else {
        if (now.next === 0) now.next = tick + 260 + now.seed * 210;
        // The crews of a broken host run with it.
        if (tick >= now.next && !wall.lost) {
          now.next = tick + 640 + ((now.seed * 97 + now.shots * 61) % 160);
          now.shots += 1;
          now.kick = 1;
          const from = { x: post.x, y: t.position.y + 3.6, z: post.z + 1 };
          const shut = WEAK.map((b, i) => ({ b, i })).filter(({ i }) => (wall.open & (1 << i)) === 0);
          // Every third stone is for the captain; the rest for the bay nearest its own side.
          const k = world.find("captain");
          if ((now.shots % 3 === 0 || shut.length === 0) && k !== null) {
            const p = must(world.get(k, og.Transform)).position;
            loose(world, from, { x: p.x, y: groundHeight(p.x, p.z), z: p.z }, { side: ATTACKER, flight: 130, arc: 15, ...THEIRS });
          } else {
            // The left post has the wall's west end, the right one its east.
            const reach = (now.seed - 1) * 17.6;
            shut.sort((a, b) => Math.abs(a.b.x - reach) - Math.abs(b.b.x - reach));
            const { b } = shut[0]!;
            loose(world, from, { x: b.x + ((now.shots * 5) % 3) - 1, y: 1.6 + (now.shots % 2) * 1.8, z: -1.2 }, { side: ATTACKER, flight: 130, arc: 13, wall: true, ...THEIRS });
          }
        }
        now.kick = Math.max(0, now.kick - 0.03);
        const back = now.kick * now.kick;
        must(world.set(e, og.Transform, { position: { x: post.x + 0.35 * OUTWARD.x * back, y: t.position.y, z: post.z + 0.35 * OUTWARD.z * back } }));
      }
      must(world.set(e, Mangonel, now));
    }

    for (const e of must(og.play.entitiesWith(world, "Boulder"))) {
      const b = must(world.get(e, Boulder));
      const u = (tick - b.loosed) / b.flight;
      if (u < 1) {
        const spin = (tick - b.loosed) * 0.09;
        must(world.set(e, og.Transform, {
          position: { x: b.from.x + (b.to.x - b.from.x) * u, y: b.from.y + (b.to.y - b.from.y) * u + 4 * b.arc * u * (1 - u), z: b.from.z + (b.to.z - b.from.z) * u },
          quaternion: og.transform.fromAxisAngle({ x: 0.8, y: 0.36, z: 0.48 }, spin),
        }));
        continue;
      }
      const at = { ...b.to };
      must(world.despawn(e));
      engines.landed += 1;
      must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, b.wall !== 0 ? "base/fx/wall-hit" : "base/fx/stone-land")), position: at, scale: b.radius > 6 ? 1.35 : 1, seed: tick, priority: 3 }));
      if (b.wall !== 0) batter(world, at, 1);
      else {
        strike(world, at, { side: b.side, radius: b.radius, damage: b.damage, push: 8, lift: 7.5, burn: b.side === DEFENDER ? 3 : 0 });
        if (b.side === ATTACKER && !wall.lost) crush(world, at);
      }
    }
  },
);

/** A stone of theirs that comes down on the captain. */
function crush(world: World, at: Vector3): void {
  const k = world.find("captain");
  if (k === null) return;
  const p = must(world.get(k, og.Transform)).position;
  const share = landed({ x: at.x, z: at.z, radius: 3.4, dx: 0, dz: 0, cone: -1 }, p.x, p.z, 0.4);
  if (share > 0) harmCaptain(world, at, 45 * share, 60 * share);
}

export function engineFacts(world: World) {
  const e = must(world.resource(Engines));
  return { stonesLoosed: e.loosed, stonesLanded: e.landed, barrages: e.barrages, mangonelsWrecked: e.wrecked, bellRange: BELL.radius };
}
