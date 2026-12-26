// The horde: some hundreds of raiders and heavies, drawn by og.CrowdAnimation
// and moved by og.nav. They run down one flow field to what bars their way,
// hew at it, pour through where it falls and make for the bell; those near the
// captain turn on him, a few at a time. A blow staggers them, throws them or
// kills them, and the dead lie a while before the ground takes them.
import { defineComponent, defineResource, defineSystem, f32, og, u32, Vector3, type Animation, type Entity, type Navigation, type World } from "@origingame/engine";
import { groundHeight } from "../lib/ground.ts";
import { BELL, GATE } from "../lib/plan.ts";
import { Blow, DEFENDER, landed } from "./blows.ts";
import { must } from "./must.ts";
import { Rampart, barred, hew } from "./walls.ts";

export const KINDS = [
  { model: "raider", hp: 34, speed: 4.6, run: "Jog_Fwd_Loop", pace: 4.4, reach: 1.7, damage: 7, swing: 64, land: 26, radius: 0.42, poise: 1, scale: 1 },
  { model: "brute", hp: 130, speed: 3.1, run: "Walk_Loop", pace: 1.6, reach: 2.1, damage: 17, swing: 84, land: 34, radius: 0.55, poise: 0.35, scale: 1.12 },
] as const;
type Kind = (typeof KINDS)[number];

export const enum Mood { March, Hunt, Swing, Stagger, Thrown, Dead }

export const Raider = defineComponent("Raider", {
  kind: u32(0), mood: u32(Mood.March), hp: f32(1), seed: u32(0),
  /** When this mood began and when it ends. */
  since: u32(0), until: u32(0),
  /** A thrown body's velocity. */
  vel: Vector3(),
  heading: f32(0),
  burning: u32(0),
  swung: u32(0),
  /** What it swings at: 0 the captain, 1 what bars the way, 2 the bell. */
  prey: u32(0),
});

export const Horde = defineResource("Horde", {
  alive: u32(0), slain: u32(0), spawned: u32(0),
  /** Struck and slain in the last tick, for the captain's hit stop and the camera. */
  struck: u32(0), fell: u32(0),
  /** How many hold a place round the captain. */
  hunting: u32(0),
  /** Harm done to the captain this tick, and from where. */
  bell: f32(1000),
});
export const BELL_HEALTH = 1000;
/** The most that go for the captain at once: enough to press him, not to bury him. */
const HUNTERS = 8;
const NOTICE = 11;
/** A struck body's flash: a glint by night, not a lamp. */
const FLASH = 0.025;
const LIE_TICKS = 420;
const SINK_TICKS = 90;
const CLIPS = ["run", "idle", "swing", "stagger", "dead", "thrown"] as const;

function rig(world: World, kind: Kind): Animation {
  return must(og.load.animation(world, `base/models/${kind.model}`));
}
function clip(world: World, kind: Kind, what: (typeof CLIPS)[number]) {
  const name = { run: kind.run, idle: "Sword_Idle", swing: "Sword_Attack", stagger: "Hit_Chest", dead: "Death01", thrown: "Death01" }[what];
  const found = rig(world, kind).clips.find((c) => c.name === name);
  if (!found) throw new Error(`base/models/${kind.model} has no clip ${name}`);
  return found;
}

/** `what` from its start at the tick's time, or from anywhere when it loops. */
function playing(world: World, r: { kind: number; seed: number }, what: (typeof CLIPS)[number], seconds = 0) {
  const kind = KINDS[r.kind]!;
  const c = clip(world, kind, what);
  const loop = what === "run" || what === "idle";
  const jitter = ((r.seed * 7919) % 1000) / 1000;
  const speed = what === "run" ? (kind.speed / kind.pace) * (0.92 + 0.16 * jitter) : seconds > 0 ? c.duration / seconds : 1;
  const now = must(world.resource(og.Time)).elapsed;
  return { clip: c.clip, loop, speed, offset: loop ? jitter * c.duration : -now * speed, fade: 0.14 };
}
function play(world: World, e: Entity, r: { kind: number; seed: number }, what: (typeof CLIPS)[number], seconds = 0): void {
  must(world.set(e, og.CrowdAnimation, playing(world, r, what, seconds)));
}

export function spawnRaider(world: World, kind: number, x: number, z: number, heading: number, seed: number, waiting: boolean): Entity {
  const k = KINDS[kind]!;
  const horde = must(world.resource(Horde));
  const jitter = ((seed * 6151) % 1000) / 1000;
  const size = k.scale * (0.95 + 0.1 * jitter);
  const e = must(world.spawn({ position: { x, y: groundHeight(x, z), z }, quaternion: og.transform.fromHeading(heading), scale: { x: size, y: size, z: size } }));
  const shade = 0.72 + 0.4 * (((seed * 3571) % 1000) / 1000);
  must(world.insert(e, og.Model, { asset: must(og.load.gltf(world, `base/models/${k.model}`)), tint: { r: shade, g: shade * 0.98, b: shade * 0.95 } }));
  must(world.insert(e, og.CrowdAnimation, { ...playing(world, { kind, seed }, waiting ? "idle" : "run"), skeleton: rig(world, k).skeleton, impostorRadius: 1.7, impostorCenter: { x: 0, y: 1, z: 0 }, impostorSize: 64 }));
  must(world.insert(e, Raider, { kind, seed, hp: k.hp, heading }));
  must(world.insert(e, og.NavAgent, { nav: must(world.resource(Rampart)).flow, target: { x: BELL.x, y: 0, z: BELL.z }, seeking: !waiting, speed: k.speed * (0.9 + 0.2 * jitter), acceleration: 14, radius: k.radius, faceMovement: true, turnSpeed: 7, slowRadius: 0.5, repathTicks: 40 }));
  must(world.insert(e, og.Crowd, { neighbours: 6, horizon: 0.9, obstacleHorizon: 0.3 }));
  horde.spawned += 1;
  if (seed % BEARERS === 6) bear(world, e, seed);
  return e;
}

/** Every so many carries a brand on his back, that the host be seen by its own light. */
const BEARERS = 13;
const brand = (seed: number) => `brand-${seed}`;
function bear(world: World, e: Entity, seed: number): void {
  const b = must(world.spawn({ name: brand(seed), parent: e, position: { x: 0.14, y: 1.72, z: -0.24 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.16), scale: { x: 1.7, y: 1.7, z: 1.7 } }));
  must(world.insert(b, og.Model, { asset: must(og.load.gltf(world, "base/models/torch")) }));
  const f = must(world.spawn({ name: `${brand(seed)}/fire`, parent: b, position: { x: 0, y: 0.55, z: 0 } }));
  must(world.insert(f, og.Vfx, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire")), scale: 0.34, seed, startTick: world.tick }));
  must(world.insert(f, og.PointLight, { color: { r: 1, g: 0.46, b: 0.15 }, intensity: 9, distance: 9, radius: 0.25, mobility: "movable" }));
}

/** The host that waits sets off, all but at once. */
export function march(world: World): void {
  for (const e of must(og.play.entitiesWith(world, "Raider"))) {
    const r = must(world.get(e, Raider));
    play(world, e, r, "run");
    must(world.set(e, og.NavAgent, { seeking: true }));
  }
}

const NONE = 0 as Navigation;

export const HordeMind = defineSystem(
  "HordeMind",
  {
    reads: [Blow, og.Time],
    writes: [Raider, Horde, Rampart, og.Camera, og.Destruction, og.Transform, og.CrowdAnimation, og.Model, og.Damaged, og.Parried, og.PoiseBroken, og.Died],
    access: { write: [og.Vfx, og.Parent, og.Destructible, og.Chunk, og.NavAgent, og.Crowd, og.Health, og.Hurt, og.Guard] },
    after: ["Captain"], state: "session", value: "playing",
  },
  (q, time, world) => {
    if (time.scaledDt === 0) return;
    const horde = must(world.resource(Horde));
    const wall = must(world.resource(Rampart));
    const dt = time.scaledDt, tick = time.tick;
    const captain = world.find("captain");
    const hero = captain === null ? null : must(world.get(captain, og.Transform)).position;
    const heroUp = captain !== null && !must(world.get(captain, og.Health)).dead;
    const blows = [...world.events(Blow)].filter((b) => (b.side & DEFENDER) !== 0);
    let alive = 0, struck = 0, fell = 0, hunting = 0;
    const blocked = barred(world);
    // Structural changes and component writes wait until the columns are let go.
    const later: (() => void)[] = [];

    for (const a of q.archetypes()) {
      const r = a.column(Raider), t = a.column(og.Transform), m = a.column(og.Model);
      for (let i = 0; i < a.count; i++) {
        const e = a.entity(i);
        const kind = KINDS[r.kind[i]!]!;
        const who = { kind: r.kind[i]!, seed: r.seed[i]! };
        const px = t.position[3 * i]!, pz = t.position[3 * i + 2]!;
        const mood = r.mood[i] as Mood;
        const enter = (next: Mood, ticks: number) => { r.mood[i] = next; r.since[i] = tick; r.until[i] = tick + ticks; };

        if (mood === Mood.Dead) {
          m.flash[i] = 0;
          const gone = tick - r.until[i]!;
          if (gone > SINK_TICKS) later.push(() => must(world.despawn(e)));
          else if (gone > 0) t.position[3 * i + 1] = groundHeight(px, pz) - 0.6 * (gone / SINK_TICKS);
          continue;
        }

        // What strikes it.
        let harm = 0, vx = 0, vz = 0, vy = 0;
        for (const b of blows) {
          const share = landed(b, px, pz, kind.radius);
          if (share === 0) continue;
          harm += b.damage * share;
          let ox = px - b.x, oz = pz - b.z;
          if (b.cone > -1) { ox = ox * 0.4 + b.dx * b.radius * 0.6; oz = oz * 0.4 + b.dz * b.radius * 0.6; }
          const d = Math.sqrt(ox * ox + oz * oz) || 1;
          vx += (ox / d) * b.push * share * kind.poise; vz += (oz / d) * b.push * share * kind.poise; vy += b.lift * share * kind.poise;
          if (b.burn > 0) r.burning[i] = tick + Math.round(b.burn * 60);
        }
        if (r.burning[i]! > tick && tick % 20 === r.seed[i]! % 20) harm += 5;
        if (harm > 0) {
          struck += 1;
          r.hp[i]! -= harm;
          m.flash[i] = FLASH;
        } else if (m.flash[i]! > 0) m.flash[i] = Math.max(0, m.flash[i]! - FLASH / 7);
        const slain = r.hp[i]! <= 0;

        if (mood === Mood.Thrown) {
          r.vel[3 * i + 1]! -= 18 * dt;
          const x = px + r.vel[3 * i]! * dt, z = pz + r.vel[3 * i + 2]! * dt, y = t.position[3 * i + 1]! + r.vel[3 * i + 1]! * dt;
          const floor = groundHeight(x, z);
          t.position[3 * i] = x; t.position[3 * i + 2] = z; t.position[3 * i + 1] = Math.max(floor, y);
          if (y <= floor && r.vel[3 * i + 1]! < 0) {
            if (slain) enter(Mood.Dead, LIE_TICKS);
            else { enter(Mood.Stagger, 50); later.push(() => { play(world, e, who, "stagger", 0.8); settle(world, e, kind, true); }); }
          }
          if (!slain || r.mood[i] !== Mood.Dead) alive += slain ? 0 : 1;
          continue;
        }
        if (slain || vy > 2.5) {
          if (slain) { fell += 1; horde.slain += 1; }
          const flung = vy > 0.5;
          if (flung) { enter(Mood.Thrown, 0); r.vel[3 * i] = vx; r.vel[3 * i + 1] = vy; r.vel[3 * i + 2] = vz; }
          else enter(Mood.Dead, LIE_TICKS);
          if (!slain) alive += 1;
          m.flash[i] = 0;
          later.push(() => { const b = world.find(brand(who.seed)); if (b !== null) must(world.despawn(b)); play(world, e, who, "dead", 0.9 + (who.seed % 5) * 0.08); must(world.remove(e, og.Crowd)); must(world.remove(e, og.NavAgent)); });
          continue;
        }
        alive += 1;
        if (harm > 0 && harm * kind.poise > 6) {
          enter(Mood.Stagger, 26);
          later.push(() => { play(world, e, who, "stagger", 0.45); must(world.set(e, og.NavAgent, { seeking: false, pushVelocity: { x: vx, y: 0, z: vz } })); });
          continue;
        }

        // On the slope they follow the ground; the nav moves them over the plane.
        if (pz < -58 || Math.abs(px) > 38) t.position[3 * i + 1] = groundHeight(px, pz);

        const hx = hero ? hero.x - px : 1e3, hz = hero ? hero.z - pz : 1e3, near = Math.sqrt(hx * hx + hz * hz);
        const face = (x: number, z: number) => { const h = Math.atan2(x, z); const s = Math.sin(h / 2), c = Math.cos(h / 2); t.quaternion[4 * i] = 0; t.quaternion[4 * i + 1] = s; t.quaternion[4 * i + 2] = 0; t.quaternion[4 * i + 3] = c; };

        if (mood === Mood.Stagger) {
          if (tick >= r.until[i]!) { enter(Mood.March, 0); later.push(() => { play(world, e, who, "run"); settle(world, e, kind, true); }); }
          continue;
        }
        if (mood === Mood.Swing) {
          if (r.prey[i] === 0) { hunting += 1; if (tick < r.since[i]! + kind.land - 6) face(hx, hz); }
          if (r.swung[i] === 0 && tick >= r.since[i]! + kind.land) {
            r.swung[i] = 1;
            const prey = r.prey[i]!;
            if (prey === 0 && heroUp && near < kind.reach + 0.7) {
              const at = { x: px, y: 1, z: pz };
              later.push(() => must(og.combat.damage(world, { target: captain!, amount: kind.damage, source: e, point: at, normal: { x: -hx / (near || 1), y: 0, z: -hz / (near || 1) } })));
            } else if (prey === 1) later.push(() => hew(world, px, pz, kind.damage));
            else if (prey === 2) horde.bell = Math.max(0, horde.bell - kind.damage * 0.1);
          }
          if (tick >= r.until[i]!) { enter(Mood.March, 0); later.push(() => { play(world, e, who, "run"); settle(world, e, kind, true); }); }
          continue;
        }

        // Marching or hunting: who is near enough to what it is after swings.
        const swing = (prey: number, dx: number, dz: number) => {
          enter(Mood.Swing, kind.swing); r.swung[i] = 0; r.prey[i] = prey; face(dx, dz);
          later.push(() => { play(world, e, who, "swing", kind.swing / 60); must(world.set(e, og.NavAgent, { seeking: false })); });
        };
        const hunts = heroUp && near < NOTICE && hunting < HUNTERS && Math.sign(hero!.z) === Math.sign(pz);
        if (hunts) hunting += 1;
        if (hunts && near < kind.reach) { swing(0, hx, hz); continue; }
        if (hunts !== (mood === Mood.Hunt)) {
          enter(hunts ? Mood.Hunt : Mood.March, 0);
          later.push(() => settle(world, e, kind, !hunts));
        }
        if (hunts) { if ((tick + who.seed) % 8 === 0) { const target = { x: hero!.x, y: 0, z: hero!.z }; later.push(() => must(world.set(e, og.NavAgent, { target }))); } continue; }
        const bx = BELL.x - px, bz = BELL.z - pz;
        if (bx * bx + bz * bz < (BELL.radius + 1.1) ** 2) { swing(2, bx, bz); continue; }
        if (blocked && pz < 0 && pz > -4.4 && Math.abs(px) < GATE.width / 2 + 0.6) swing(1, 0, 1);
      }
      a.release();
    }
    for (const run of later) run();
    Object.assign(horde, { alive, struck, fell, hunting });
    wall.pressed = alive;
    og.assert.always(horde.slain <= horde.spawned, "no more fall than came", { slain: horde.slain, spawned: horde.spawned });
    if (fell > 0) og.assert.reachable("a raider falls");
  },
);

/** Back on its feet: down the flow field, or straight for the captain. */
function settle(world: World, e: Entity, kind: Kind, march: boolean): void {
  if (!world.alive(e) || !world.has(e, Raider)) return;
  const nav = march ? must(world.resource(Rampart)).flow : NONE;
  const desc = { nav, seeking: true, target: { x: BELL.x, y: 0, z: BELL.z }, standoff: march ? 0 : kind.reach * 0.75 };
  if (world.has(e, og.NavAgent)) must(world.set(e, og.NavAgent, desc));
  else {
    must(world.insert(e, og.NavAgent, { ...desc, speed: kind.speed, acceleration: 14, radius: kind.radius, faceMovement: true, turnSpeed: 7, slowRadius: 0.5, repathTicks: 40 }));
    must(world.insert(e, og.Crowd, { neighbours: 6, horizon: 0.9, obstacleHorizon: 0.3 }));
  }
}

export function hordeFacts(world: World) {
  const h = must(world.resource(Horde));
  return { hordeAlive: h.alive, hordeSlain: h.slain, hordeSpawned: h.spawned, hordeHunting: h.hunting, bell: Math.round(h.bell) };
}
