// The horde: some hundreds of raiders and heavies, drawn by og.CrowdAnimation
// and moved by og.nav. They run down one flow field to what bars their way,
// hew at it, pour through where it falls and make for the bell; those near the
// captain turn on him, and lean on whatever stands fast before them. They have
// weight: one who is thrown throws those he meets, stakes and walls kill whom
// they stop, pitch holds them, and fire goes with them. The dead lie a while
// before the ground takes them.
import { bool, defineComponent, defineResource, defineSystem, f32, og, u32, Vector3, type Animation, type Entity, type Navigation, type World } from "@origingame/engine";
import { PASS, along, groundHeight } from "../lib/ground.ts";
import { BELL, GATE } from "../lib/plan.ts";
import { TOLLS } from "../lib/tolls.ts";
import { Timber } from "../lib/timber.ts";
import { Blow, DEFENDER, Stand, beforeLine, landed } from "./blows.ts";
import { barricaded } from "./field.ts";
import { harmCaptain } from "./harm.ts";
import { Captain_ } from "./captain.ts";
import { must } from "./must.ts";
import { POOL, Pool, pools } from "./pitch.ts";
import { Rampart, WEAK, barred, hew } from "./walls.ts";

export const KINDS = [
  { model: "raider", hp: 34, speed: 4.6, run: "Jog_Fwd_Loop", pace: 4.4, reach: 1.7, damage: 5, swing: 64, land: 26, radius: 0.42, poise: 1, scale: 1 },
  { model: "brute", hp: 130, speed: 3.1, run: "Walk_Loop", pace: 1.6, reach: 2.1, damage: 13, swing: 84, land: 34, radius: 0.55, poise: 0.35, scale: 1.12 },
] as const;
type Kind = (typeof KINDS)[number];

export const enum Mood { March, Hunt, Swing, Stagger, Thrown, Dead, Press }

export const Raider = defineComponent("Raider", {
  kind: u32(0), mood: u32(Mood.March), hp: f32(1), seed: u32(0),
  /** When this mood began and when it ends. */
  since: u32(0), until: u32(0),
  /** A thrown body's velocity. */
  vel: Vector3(),
  heading: f32(0),
  burning: u32(0),
  /** He wades in pitch, and carries it. */
  tarred: bool(false),
  swung: u32(0),
  /** His burning has been shown. */
  shown: bool(false),
  /** What it swings at: 0 the captain, 1 what bars the way, 2 the bell, 3 the reserve's line. */
  prey: u32(0),
});

export const Horde = defineResource("Horde", {
  alive: u32(0), slain: u32(0), spawned: u32(0),
  /** Struck and slain in the last tick, for the captain's hit stop and the camera. */
  struck: u32(0), fell: u32(0),
  /** How many hold a place round the captain. */
  hunting: u32(0),
  /** Killed on the stakes and against the walls. */
  dashed: u32(0),
  /** The most that go for the captain at once: enough to press him, not to bury him. */
  places: u32(10),
  bell: f32(1000),
});
export const BELL_HEALTH = 1000;
const NOTICE = 15;
/** He is on neither side of the wall this near its middle, and both sides come at him. */
const IN_THE_GAP = 3;
/** How many more come at him while his shield stands: they mean to bear it down. */
const BEAR_DOWN = 18;
/** As fast as this along the ground a body throws whom it meets, and dies on stakes or stone. */
const HURTLING = 4;
/** How near the wall's middle a thrown body strikes its face. */
const WALL_FACE = 2.05;
/** A push this hard (m²/s²) throws a man. */
const OFF_HIS_FEET = 18;
const LEAN = { reach: 1.45, every: 80, shield: 3 } as const;
/** The most that are seen to burn at once. */
const ALIGHT = 14;
const LIE_TICKS = 420;
const SINK_TICKS = 90;
const CLIPS = ["run", "idle", "swing", "stagger", "dead", "thrown", "press"] as const;

function rig(world: World, kind: Kind): Animation {
  return must(og.load.animation(world, `base/models/${kind.model}`));
}
function clip(world: World, kind: Kind, what: (typeof CLIPS)[number]) {
  const name = { run: kind.run, idle: "Sword_Idle", swing: "Sword_Attack", stagger: "Hit_Chest", dead: "Death01", thrown: "Death01", press: "Push_Loop" }[what];
  const found = rig(world, kind).clips.find((c) => c.name === name);
  if (!found) throw new Error(`base/models/${kind.model} has no clip ${name}`);
  return found;
}

/** `what` from its start at the tick's time, or from anywhere when it loops. */
function playing(world: World, r: { kind: number; seed: number }, what: (typeof CLIPS)[number], seconds = 0) {
  const kind = KINDS[r.kind]!;
  const c = clip(world, kind, what);
  const loop = what === "run" || what === "idle" || what === "press";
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
/** The pole and its bound head, which every brand is drawn as. */
export function startHorde(world: World): void {
  const t = new Timber().limb([0, 0, 0], [0, 1.85, 0], 0.022, 0.02, 6).limb([0, 1.8, 0], [0, 2.04, 0], 0.04, 0.055, 8);
  const e = must(world.spawn({ name: "brand-pattern", position: { x: 0, y: -50, z: 0 } }));
  must(world.insert(e, og.Mesh, { geometry: must(og.render.bufferGeometry(world, t.skin())), material: must(og.render.standardMaterial(world, { color: { r: 0.07, g: 0.045, b: 0.03 }, roughness: 0.95 })) }));
}
const brand = (seed: number) => `brand-${seed}`;
function bear(world: World, e: Entity, seed: number): void {
  const pattern = must(world.get(world.find("brand-pattern")!, og.Mesh));
  const b = must(world.spawn({ name: brand(seed), parent: e, position: { x: 0.16, y: 0.85, z: -0.26 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.12) }));
  must(world.insert(b, og.Mesh, { geometry: pattern.geometry, material: pattern.material, castShadow: true }));
  const f = must(world.spawn({ name: `${brand(seed)}/fire`, parent: b, position: { x: 0, y: 2.1, z: 0 } }));
  must(world.insert(f, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/brand")), scale: 0.34, seed, startTick: world.tick }));
  const light = must(world.spawn({ name: `${brand(seed)}/light`, parent: b, position: { x: 0, y: 2.6, z: 0 } }));
  must(world.insert(light, og.PointLight, { color: { r: 1, g: 0.46, b: 0.15 }, intensity: 9, distance: 9, radius: 0.25, mobility: "movable" }));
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

/** He is seen to burn, and goes on burning where he falls. */
export const Alight = defineComponent("Alight", { since: u32(0) });
function kindle(world: World, e: Entity): void {
  const f = must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/alight")), parent: e, seed: world.tick, priority: 1 }));
  must(world.insert(f, Alight, { since: world.tick }));
}

export const HordeMind = defineSystem(
  "HordeMind",
  {
    reads: [Blow, og.Time],
    writes: [Raider, Horde, Stand, Rampart, og.Camera, og.Destruction, og.Transform, og.CrowdAnimation, og.Model, og.Damaged, og.Parried, og.PoiseBroken, og.Died],
    access: { read: [Pool], write: [Alight, Captain_, og.Vfx, og.Parent, og.Destructible, og.Chunk, og.NavAgent, og.Crowd, og.Health, og.Hurt, og.Guard] },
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
    const blocked = barred(world), routed = wall.lost;
    const stand = must(world.resource(Stand));
    const lined = stand.line > 0 && tick < stand.until;
    const tar = pools(world);
    const places = horde.places + (stand.set ? BEAR_DOWN : 0);
    // How far the last stroke's sound had run a tick ago, and has now.
    const rung = stand.tolled === 0 ? 1e9 : ((tick - stand.tolled) / 60) * TOLLS.speed, ran = TOLLS.speed / 60;
    let press = 0, lean = 0, alight = must(og.play.entitiesWith(world, "Alight")).length;
    // Structural changes and component writes wait until the columns are let go.
    const later: (() => void)[] = [];

    // Who hurtles: x, z, vx, vz each.
    const hurtling: number[] = [];
    for (const a of q.archetypes()) {
      const r = a.column(Raider), t = a.column(og.Transform);
      for (let i = 0; i < a.count; i++) {
        if (r.mood[i] !== Mood.Thrown || t.position[3 * i + 1]! > 1.7) continue;
        const vx = r.vel[3 * i]!, vz = r.vel[3 * i + 2]!;
        if (vx * vx + vz * vz > HURTLING * HURTLING) hurtling.push(t.position[3 * i]!, t.position[3 * i + 2]!, vx, vz);
      }
      a.release();
    }

    for (const a of q.archetypes()) {
      const r = a.column(Raider), t = a.column(og.Transform);
      for (let i = 0; i < a.count; i++) {
        const e = a.entity(i);
        const kind = KINDS[r.kind[i]!]!;
        const who = { kind: r.kind[i]!, seed: r.seed[i]! };
        const px = t.position[3 * i]!, pz = t.position[3 * i + 2]!;
        const mood = r.mood[i] as Mood;
        const enter = (next: Mood, ticks: number) => { r.mood[i] = next; r.since[i] = tick; r.until[i] = tick + ticks; };

        if (mood === Mood.Dead) {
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
        const burns = r.burning[i]! > tick;
        if (burns && tick % 20 === r.seed[i]! % 20) harm += r.tarred[i] ? 7 : 4;
        if (burns && alight < ALIGHT && tick % 6 === r.seed[i]! % 6 && r.burning[i]! - tick > 90 && r.seed[i]! % 2 === 0 && !r.shown[i]) { alight += 1; r.shown[i] = 1; later.push(() => kindle(world, e)); }
        // Thrown against, they go down with him: a rank falls on the rank behind it.
        if (mood !== Mood.Thrown) for (let h = 0; h < hurtling.length; h += 4) {
          const ox = px - hurtling[h]!, oz = pz - hurtling[h + 1]!, hvx = hurtling[h + 2]!, hvz = hurtling[h + 3]!;
          if (ox * ox + oz * oz > 0.95 || ox * hvx + oz * hvz < 0) continue;
          harm += 9; vx += hvx * 0.72 * kind.poise; vz += hvz * 0.72 * kind.poise; vy += 1.1 * kind.poise;
          break;
        }
        if (harm > 0) {
          struck += 1;
          r.hp[i]! -= harm;
        }
        const slain = r.hp[i]! <= 0;

        if (mood === Mood.Thrown) {
          r.vel[3 * i + 1]! -= 18 * dt;
          const x = px + r.vel[3 * i]! * dt, z = pz + r.vel[3 * i + 2]! * dt, y = t.position[3 * i + 1]! + r.vel[3 * i + 1]! * dt;
          const floor = groundHeight(x, z);
          t.position[3 * i] = x; t.position[3 * i + 2] = z; t.position[3 * i + 1] = Math.max(floor, y);
          const pace = Math.sqrt(r.vel[3 * i]! ** 2 + r.vel[3 * i + 2]! ** 2);
          const wallward = Math.abs(z) < WALL_FACE && z * r.vel[3 * i + 2]! < 0 && !passable(world, x);
          if (wallward) { r.vel[3 * i + 2] = -0.15 * r.vel[3 * i + 2]!; t.position[3 * i + 2] = pz; }
          if (pace > HURTLING * 0.75 && !slain && y - floor < 1.9 && (wallward || barricaded(x, z, 0.4))) {
            r.hp[i] = 0; fell += 1; horde.slain += 1; horde.dashed += 1;
            if (!wallward) { r.vel[3 * i] = 0; r.vel[3 * i + 2] = 0; }
            og.assert.reachable("stakes and walls take the thrown");
            continue;
          }
          if (y <= floor && r.vel[3 * i + 1]! < 0) {
            if (slain) enter(Mood.Dead, LIE_TICKS);
            else { enter(Mood.Stagger, 50); later.push(() => { play(world, e, who, "stagger", 0.8); settle(world, e, kind, true); }); }
          }
          if (!slain || r.mood[i] !== Mood.Dead) alive += slain ? 0 : 1;
          continue;
        }
        if (slain || vy > 2.5 || vx * vx + vz * vz > OFF_HIS_FEET) {
          if (slain) { fell += 1; horde.slain += 1; }
          const flung = vy > 0.5 || vx * vx + vz * vz > OFF_HIS_FEET;
          if (flung) { enter(Mood.Thrown, 0); r.vel[3 * i] = vx; r.vel[3 * i + 1] = Math.max(vy, 2.3); r.vel[3 * i + 2] = vz; }
          else enter(Mood.Dead, LIE_TICKS);
          if (!slain) alive += 1;
          later.push(() => { const b = world.find(brand(who.seed)); if (b !== null) must(world.despawn(b)); play(world, e, who, "dead", 0.9 + (who.seed % 5) * 0.08); must(world.remove(e, og.Crowd)); must(world.remove(e, og.NavAgent)); });
          continue;
        }
        alive += 1;
        if (harm > 0 && harm * kind.poise > 6) {
          enter(Mood.Stagger, 26);
          later.push(() => { play(world, e, who, "stagger", 0.45); must(world.set(e, og.NavAgent, { seeking: false, pushVelocity: { x: vx, y: 0, z: vz } })); });
          continue;
        }

        // The bell's stroke goes over him, and he stops his ears.
        if (rung < TOLLS.reach + 2) {
          const ox = px - BELL.x, oz = pz - BELL.z, d = Math.sqrt(ox * ox + oz * oz);
          if (d > rung - ran && d <= rung) {
            enter(Mood.Stagger, 58);
            later.push(() => { play(world, e, who, "stagger", 0.95); must(world.set(e, og.NavAgent, { seeking: false, pushVelocity: { x: (ox / d) * 4.5, y: 0, z: (oz / d) * 4.5 } })); });
            continue;
          }
        }
        // Pitch holds him while he wades in it.
        const wades = tar.some((p) => (px - p.x) ** 2 + (pz - p.z) ** 2 < POOL.radius * POOL.radius);
        if (wades !== Boolean(r.tarred[i])) { r.tarred[i] = wades ? 1 : 0; later.push(() => must(world.set(e, og.NavAgent, { speed: kind.speed * (wades ? 0.34 : 1) }))); }

        // On the slope they follow the ground; the nav moves them over the plane.
        const up = along(px, pz);
        if (up > PASS.foot || pz < -38) t.position[3 * i + 1] = groundHeight(px, pz);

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
              later.push(() => harmCaptain(world, { x: px, z: pz, source: e }, kind.damage, kind.damage * 0.45));
            } else if (prey === 3) lean += kind.damage;
            else if (prey === 1) later.push(() => hew(world, px, pz, kind.damage));
            else if (prey === 2) horde.bell = Math.max(0, horde.bell - kind.damage * 0.018);
          }
          // Before a standing shield he does not draw back for another blow: he leans on it.
          if (tick >= r.until[i]! || (r.swung[i] !== 0 && r.prey[i] === 0 && stand.set)) { enter(Mood.March, 0); later.push(() => { play(world, e, who, "run"); settle(world, e, kind, true); }); }
          continue;
        }

        // He leans on what stands fast before him: the captain's shield, for as long as it stands.
        const front = stand.set && heroUp && near < LEAN.reach + kind.radius + 0.75 * Math.min(1, press / 7) && -(hx * stand.dx + hz * stand.dz) / (near || 1) > 0.25;
        if (mood === Mood.Press) {
          if (!front) { enter(Mood.March, 0); later.push(() => { play(world, e, who, "run"); settle(world, e, kind, true); }); continue; }
          press += kind.poise < 1 ? 3 : 1; hunting += 1;
          face(hx, hz);
          if ((tick + who.seed * 13) % LEAN.every === 0) later.push(() => harmCaptain(world, { x: px, z: pz, source: e }, 0, LEAN.shield));
          continue;
        }
        if (front && !routed) {
          enter(Mood.Press, 0); press += kind.poise < 1 ? 3 : 1; hunting += 1;
          later.push(() => { play(world, e, who, "press"); must(world.set(e, og.NavAgent, { seeking: false })); });
          continue;
        }

        // Marching or hunting: who is near enough to what it is after swings.
        const swing = (prey: number, dx: number, dz: number) => {
          enter(Mood.Swing, kind.swing); r.swung[i] = 0; r.prey[i] = prey; face(dx, dz);
          later.push(() => { play(world, e, who, "swing", kind.swing / 60); must(world.set(e, og.NavAgent, { seeking: false })); });
        };
        if (routed && up > PASS.end - 12) { later.push(() => must(world.despawn(e))); continue; }
        const hunts = !routed && heroUp && near < NOTICE && hunting < places && (hero!.z * pz > 0 || Math.abs(hero!.z) < IN_THE_GAP);
        if (hunts) hunting += 1;
        if (hunts && near < kind.reach) { swing(0, hx, hz); continue; }
        if (hunts !== (mood === Mood.Hunt)) {
          enter(hunts ? Mood.Hunt : Mood.March, 0);
          later.push(() => settle(world, e, kind, !hunts));
        }
        if (hunts) { if ((tick + who.seed) % 8 === 0) { const target = { x: hero!.x, y: 0, z: hero!.z }; later.push(() => must(world.set(e, og.NavAgent, { target }))); } continue; }
        if (lined && !routed) {
          const off = beforeLine(stand, px, pz);
          if (off !== null && off > -0.6 && off < kind.reach + 0.25) { swing(3, -stand.lineDx, -stand.lineDz); continue; }
        }
        const bx = BELL.x - px, bz = BELL.z - pz;
        if (!routed && bx * bx + bz * bz < (BELL.radius + 1.1) ** 2) { swing(2, bx, bz); continue; }
        if (blocked && !routed && pz < 0 && pz > -4.4 && Math.abs(px) < GATE.width / 2 + 0.6) swing(1, 0, 1);
      }
      a.release();
    }
    for (const run of later) run();
    Object.assign(horde, { alive, struck, fell, hunting });
    stand.press = press;
    if (lean > 0) stand.line = Math.max(0, stand.line - lean);
    wall.pressed = alive;
    og.assert.always(horde.slain <= horde.spawned, "no more fall than came", { slain: horde.slain, spawned: horde.spawned });
    if (fell > 0) og.assert.reachable("a raider falls");
  },
);

/** Whether a way in stands open at `x`. */
function passable(world: World, x: number): boolean {
  const r = must(world.resource(Rampart));
  return (r.gateDown && Math.abs(x) < GATE.width / 2) || WEAK.some((b, i) => (r.open & (1 << i)) !== 0 && Math.abs(x - b.x) < 2.6);
}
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
  return { hordeAlive: h.alive, hordeSlain: h.slain, hordeSpawned: h.spawned, hordeHunting: h.hunting, bell: Math.round(h.bell), dashed: h.dashed };
}
