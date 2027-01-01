// The Bellbreaker, who comes when his host is well spent. He walks at the
// captain and sweeps, slams or charges, each told before it lands: by his
// wind-up and by a mark on the ground. A charge that meets a weak bay goes
// through it, and leaves him reeling; so does enough harm in a short while,
// and then every blow counts for more. At half his health he roars, his slam
// sends a ring of fire along the ground, and he charges more often. The horde
// breaks when he falls.
import { bool, defineComponent, defineSystem, f32, math, og, u32, type World } from "@origingame/engine";
import { PASS, groundHeight, pass } from "../lib/ground.ts";
import { Blow, DEFENDER, Stand, beforeLine, landed, warn } from "./blows.ts";
import { Captain_ } from "./captain.ts";
import { harmCaptain } from "./harm.ts";
import { Horde } from "./horde.ts";
import { LAYER_BODIES } from "./layers.ts";
import { must } from "./must.ts";
import { Rampart, WEAK, ram, rout } from "./walls.ts";

export const WARLORD = { health: 1650, poise: 420, reach: 1.5, walk: 3, stride: 5.4, charge: 11, turn: 2.6 } as const;
/** How many of the host must fall before he comes, or how long after the last way in opened. */
const SPENT = 300;
const PATIENCE = 60 * 60;
/** How many still press the captain once he has come: the rest make him room. */
const BESIDE = 8;
/** Where he waits, and where he is first seen walking. */
const POST = pass(PASS.end - 2, 0);
const ENTRY = pass(78, 0);
/** How long after his fall the night is held. */
export const HELD_AFTER = 190;
/** How long the view is his as he comes. */
export const ENTRANCE_TICKS = 170;

export const enum Act { Move, Sweep, Slam, Roar, Reel, Fall, Wind, Charge }
/** Ticks from a move's start to its blow, and to its end; metres, harm. */
const SWEEP = { land: 60, end: 112, reach: 5.6, cone: -0.1, damage: 28 } as const;
const SLAM = { land: 90, end: 130, ahead: 3.4, radius: 4.6, damage: 46 } as const;
const CHARGE = { wind: 50, ticks: 130, radius: 2.4, damage: 36 } as const;
/** How his hand turns the hammer where the moves, most made for an empty hand, do not: its head down on the ground as he stands, clear of his body as he runs, roars and reels, and clear of the ground as he swings it back for the slam. */
const WRIST = {
  rest: { x: 0.5368, y: 0.0738, z: -0.2446, w: 0.8041 },
  run: { x: -0.0809, y: 0.3839, z: -0.1862, w: 0.9008 },
  roar: { x: -0.0849, y: 0.2297, z: -0.2743, w: 0.9299 },
  reel: { x: 0.2376, y: -0.016, z: -0.8948, w: 0.3775 },
  raise: { x: -0.7055, y: -0.6699, z: -0.2253, w: 0.0534 },
} as const;
const RING = { speed: 13, reach: 17, width: 1.1, damage: 24 } as const;
const ROAR_TICKS = 150;
const REEL_TICKS = 170;
/** What a blow counts for while he reels. */
const REELING = 1.6;
/** What each takes from a shield that is set against it: the slam and the charge are not to be stood. */
const ON_SHIELD = { sweep: 48, slam: 95, charge: 100, ring: 20 } as const;

export const Warlord = defineComponent("Warlord", {
  hp: f32(WARLORD.health), poise: f32(WARLORD.poise),
  /** The tick he came, 0 before; the tick he fell. */
  came: u32(0), fell: u32(0),
  act: u32(Act.Move), since: u32(0), ready: u32(0), moves: u32(0),
  heading: f32(0), speed: f32(0),
  enraged: bool(false), hit: bool(false),
  /** The ring of fire: when it left, from where; 0 when there is none. */
  ring: u32(0), ringX: f32(0), ringZ: f32(0), ringHit: bool(false),
});

export function startWarlord(world: World): void {
  const e = must(world.instantiate(must(og.load.gltf(world, "base/models/warlord")), { name: "warlord", position: { x: POST.x, y: groundHeight(POST.x, POST.z), z: POST.z } }));
  must(world.insert(e, og.Skeleton, { asset: must(og.load.animation(world, "base/models/warlord")).skeleton, rootMotion: "off" }));
  must(world.insert(e, og.AnimationGraph, { asset: must(og.load.animgraph(world, "base/anim/warlord")) }));
  must(world.insert(e, og.RigidBody, { kind: "kinematic" }));
  must(world.insert(e, og.Collider, { shape: "capsule", radius: 1.05, height: 2.2, offset: { x: 0, y: 2.15, z: 0 }, layers: LAYER_BODIES }));
  must(world.insert(e, Warlord, {}));
  // Its shaft lies across his palm, at the roots of the fingers that close on it, turned so the slam brings the head down before him.
  const hammer = must(world.instantiate(must(og.load.gltf(world, "base/models/hammer")), { name: "warlord/hammer", parent: e, position: { x: -0.509, y: 0.017, z: 0.7342 }, quaternion: { x: 0.05566, y: 0.50967, z: 0.54199, w: 0.66587 } }));
  must(world.insert(hammer, og.BoneAttachment, { bone: "rightHand", inheritScale: false }));
  for (const [name, targetQuaternion] of Object.entries(WRIST)) {
    must(world.insert(must(world.spawn({ name: `warlord/${name}`, parent: e, bare: true })), og.IkChain, { skeleton: e, bone: "rightHand", space: "model", originBone: "rightHand", weight: 0, targetQuaternion, rotationWeight: 1 }));
  }
  // Embers in the broken helm, seen from across the field.
  const glow = must(world.spawn({ name: "warlord/glow", parent: e, position: { x: 0, y: 3.7, z: 1.9 } }));
  must(world.insert(glow, og.PointLight, { color: { r: 1, g: 0.34, b: 0.08 }, intensity: 8, distance: 9, radius: 0.5, mobility: "movable" }));
}

/** Where he must walk to come at (x, z): through a way in when the wall is between them. */
function toward(world: World, px: number, pz: number, x: number, z: number): { x: number; z: number; barred: boolean } {
  if ((pz < 0) === (z < 0)) return { x, z, barred: false };
  const wall = must(world.resource(Rampart));
  const ways = [...(wall.gateDown ? [0] : []), ...WEAK.filter((_, i) => (wall.open & (1 << i)) !== 0).map((b) => b.x)];
  // No way in: he makes one, through the bay nearest him.
  if (ways.length === 0) return { x: WEAK.map((b) => b.x).sort((a, b) => Math.abs(a - px) - Math.abs(b - px))[0]!, z: -9, barred: true };
  const way = ways.sort((a, b) => Math.abs(a - px) + Math.abs(a - x) - Math.abs(b - px) - Math.abs(b - x))[0]!;
  const side = pz < 0 ? -1 : 1;
  return Math.abs(px - way) > 0.8 ? { x: way, z: side * 5.5, barred: false } : { x: way, z: -side * 6, barred: false };
}

const spark = (world: World, id: string, x: number, z: number, scale: number, y = 0) =>
  must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, id)), position: { x, y: groundHeight(x, z) + y, z }, scale, seed: world.tick, priority: 4 }));

export const Bellbreaker = defineSystem(
  "Bellbreaker",
  {
    reads: [Blow, og.Time],
    writes: [Warlord, Stand, Horde, Rampart, og.Transform, og.AnimationGraph, og.Camera, og.Destruction, og.Damaged, og.Parried, og.PoiseBroken, og.Died],
    access: { write: [Captain_, og.IkChain, og.Vfx, og.PointLight, og.Parent, og.Mesh, og.Destructible, og.Chunk, og.Collider, og.Health, og.Hurt, og.Guard] },
    after: ["Waves", "Siegecraft"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    const dt = time.scaledDt, tick = time.tick;
    if (dt === 0) return;
    const e = world.find("warlord")!;
    const w = { ...must(world.get(e, Warlord)) };
    const horde = must(world.resource(Horde));
    const t = must(world.get(e, og.Transform));
    let { x, z } = t.position;
    const enter = (act: Act) => Object.assign(w, { act, since: tick, hit: false });

    if (w.came === 0) {
      const { fellAt } = must(world.resource(Rampart));
      // He does not come in on the city's last word.
      if (must(world.resource(Stand)).calling || (horde.slain < SPENT && (fellAt === 0 || tick - fellAt < PATIENCE))) return;
      Object.assign(w, { came: tick, ready: tick + ENTRANCE_TICKS });
      horde.places = BESIDE;
      must(world.resource(Stand)).duel = true;
      ({ x, z } = ENTRY);
      og.assert.reachable("the Bellbreaker comes");
    }

    const k = world.find("captain")!;
    const hero = must(world.get(k, og.Transform)).position;
    const heroUp = !must(world.get(k, og.Health)).dead;
    const dx = hero.x - x, dz = hero.z - z, near = math.sqrt(dx * dx + dz * dz);
    const age = tick - w.since;
    const hurtHero = (amount: number, shield: number) => harmCaptain(world, { x, z, source: e }, amount, shield);
    // Spears do not stop him: he goes through the line, and it is gone.
    const stand = must(world.resource(Stand));
    if (stand.line > 0) { const off = beforeLine(stand, x, z, 1); if (off !== null && Math.abs(off) < 2.2) stand.line = 0; }

    // What strikes him.
    let harm = 0;
    if (w.act !== Act.Fall && tick - w.came > ENTRANCE_TICKS) for (const b of world.events(Blow)) if ((b.side & DEFENDER) !== 0) harm += (w.act === Act.Reel ? b.damage * REELING + b.crush : b.damage) * landed(b, x, z, WARLORD.reach);
    if (harm > 0) {
      w.hp = Math.max(0, w.hp - harm);
      horde.struck += 1;
      if (harm > 30 || tick % 12 === 0) spark(world, "base/fx/iron-hit", x + dx / (near || 1), z + dz / (near || 1), 1, 1.7);
      if (w.hp === 0) {
        enter(Act.Fall);
        w.fell = tick;
        rout(world);
        // The night is his: nothing still in the air takes it back.
        must(world.set(k, og.Hurt, { invulnerableUntil: 0xffffffff }));
        must(og.time.hitStop(world, 14));
        must(og.camera.shake(world, 0.6));
        og.assert.reachable("the Bellbreaker falls");
      } else if (w.act !== Act.Reel && w.act !== Act.Roar) {
        w.poise -= harm;
        if (w.poise <= 0) { w.poise = WARLORD.poise; enter(Act.Reel); og.assert.reachable("the Bellbreaker reels"); }
      }
    } else if (w.act !== Act.Reel) w.poise = Math.min(WARLORD.poise, w.poise + 20 * dt);

    // He turns on what he is after, but not once a blow is on its way.
    const steer = (tx: number, tz: number, rate: number) => {
      const off = math.atan2(math.sin(math.atan2(tx - x, tz - z) - w.heading), math.cos(math.atan2(tx - x, tz - z) - w.heading));
      w.heading += Math.max(-rate * dt, Math.min(rate * dt, off));
      return Math.abs(off);
    };
    const go = (pace: number) => {
      w.speed += Math.max(-14 * dt, Math.min(14 * dt, pace - w.speed));
      x += math.sin(w.heading) * w.speed * dt;
      z += math.cos(w.heading) * w.speed * dt;
    };
    const fury = w.enraged ? 1.25 : 1;

    switch (w.act as Act) {
      case Act.Move: {
        if (!w.enraged && w.hp < WARLORD.health / 2) { w.enraged = true; enter(Act.Roar); og.assert.reachable("the Bellbreaker is enraged"); break; }
        if (!heroUp) { go(0); break; }
        const goal = toward(world, x, z, hero.x, hero.z);
        const gx = goal.x - x, gz = goal.z - z, left = math.sqrt(gx * gx + gz * gz);
        if (goal.barred && left < 2.5) { if (steer(goal.x, 0, WARLORD.turn) < 0.08) enter(Act.Wind); go(0); break; }
        const off = steer(goal.x, goal.z, WARLORD.turn * fury);
        const open = (hero.z < 0) === (z < 0);
        // From afar he strides; in reach he stalks.
        go(open && near < 3.6 ? 0 : (near > 22 && tick - w.came > ENTRANCE_TICKS ? WARLORD.stride : WARLORD.walk) * fury * (off > 1 ? 0.25 : 1));
        if (!open || tick < w.ready || off > 0.5) break;
        if (near > 9 && near < 26 && (w.moves % (w.enraged ? 2 : 3)) === 1) enter(Act.Wind);
        else if (near < SLAM.ahead + 3 && w.moves % 2 === 0) {
          enter(Act.Slam);
          const sx = x + math.sin(w.heading) * SLAM.ahead, sz = z + math.cos(w.heading) * SLAM.ahead;
          warn(world, "base/fx/mark-warlord", { x: sx, y: groundHeight(sx, sz), z: sz }, SLAM.land, tick);
        } else if (near < SWEEP.reach - 0.4) enter(Act.Sweep);
        else break;
        w.moves += 1;
        break;
      }
      case Act.Sweep: {
        if (age < 34) steer(hero.x, hero.z, WARLORD.turn);
        go(age > 40 && age < SWEEP.land ? 2.5 : 0);
        if (age === SWEEP.land) {
          must(og.camera.shake(world, 0.2));
          if (landed({ x, z, radius: SWEEP.reach, dx: math.sin(w.heading), dz: math.cos(w.heading), cone: SWEEP.cone }, hero.x, hero.z, 0.4) > 0) hurtHero(SWEEP.damage, ON_SHIELD.sweep);
        }
        if (age >= SWEEP.end) enter(Act.Move);
        break;
      }
      case Act.Slam: {
        go(0);
        if (age === SLAM.land) {
          const at = { x: x + math.sin(w.heading) * SLAM.ahead, z: z + math.cos(w.heading) * SLAM.ahead };
          spark(world, "base/fx/stone-land", at.x, at.z, 1.25);
          must(og.camera.shake(world, 0.5));
          const share = landed({ ...at, radius: SLAM.radius, dx: 0, dz: 0, cone: -1 }, hero.x, hero.z, 0.4);
          if (share > 0) hurtHero(SLAM.damage * share, ON_SHIELD.slam);
          if (w.enraged) {
            Object.assign(w, { ring: tick, ringX: at.x, ringZ: at.z, ringHit: false });
            spark(world, "base/fx/fire-ring", at.x, at.z, 1, 0.1);
          }
        }
        if (age >= SLAM.end) enter(Act.Move);
        break;
      }
      case Act.Wind: {
        go(0);
        // At the wall his heading is set; in the open he follows the captain until he goes.
        if ((hero.z < 0) === (z < 0) && age < CHARGE.wind - 12) steer(hero.x, hero.z, WARLORD.turn * 1.5);
        if (age >= CHARGE.wind) enter(Act.Charge);
        break;
      }
      case Act.Charge: {
        go(WARLORD.charge * fury);
        if (age % 9 === 0) spark(world, "base/fx/stone-dust", x, z, 2);
        if (!w.hit && near < CHARGE.radius) { w.hit = true; hurtHero(CHARGE.damage, ON_SHIELD.charge); }
        if (x > 37) { x = 37; enter(Act.Reel); break; }
        // The wall: a weak bay gives way before him, the rest does not.
        const faces = Math.abs(z) < 3.4 && math.cos(w.heading) * z < 0;
        if (faces) {
          const bay = WEAK.findIndex((b) => Math.abs(b.x - x) < 3.4);
          const wall = must(world.resource(Rampart));
          const through = (bay >= 0 && (wall.open & (1 << bay)) !== 0) || (wall.gateDown && Math.abs(x) < 1.6);
          if (!through) {
            if (bay >= 0) { ram(world, bay); og.assert.reachable("the Bellbreaker breaks the wall"); }
            must(og.camera.shake(world, 0.7));
            z = Math.sign(z) * 3.4;
            w.speed = 0;
            enter(Act.Reel);
            break;
          }
        }
        if (age >= CHARGE.ticks || (w.hit && age > 24) || z > 20 || (age > 30 && math.sin(w.heading) * dx + math.cos(w.heading) * dz < -4)) enter(Act.Move);
        break;
      }
      case Act.Roar: {
        go(0);
        steer(hero.x, hero.z, 1);
        if (age === 50) must(og.camera.shake(world, 0.45));
        if (age >= ROAR_TICKS) enter(Act.Move);
        break;
      }
      case Act.Reel: go(0); if (age >= REEL_TICKS) enter(Act.Move); break;
      case Act.Fall: go(0); break;
    }
    // A breath between his moves.
    if (w.act === Act.Move && w.since === tick) w.ready = tick + (w.enraged ? 34 : 58);

    if (w.ring > 0) {
      const r = SLAM.radius + (tick - w.ring) / 60 * RING.speed;
      const ox = hero.x - w.ringX, oz = hero.z - w.ringZ, d = math.sqrt(ox * ox + oz * oz);
      if (!w.ringHit && Math.abs(d - r) < RING.width) { w.ringHit = true; hurtHero(RING.damage, ON_SHIELD.ring); }
      if (r > RING.reach) w.ring = 0;
    }

    const action = w.act === Act.Wind ? Act.Roar : w.act === Act.Charge ? Act.Move : w.act;
    must(og.anim.setParams(world, e, { speed: w.speed, action }));
    const turns = {
      rest: action === Act.Move ? Math.max(0, 1 - w.speed / WARLORD.walk) : 0,
      run: action === Act.Move ? Math.min(1, Math.max(0, w.speed - WARLORD.stride) / (WARLORD.charge - WARLORD.stride)) : 0,
      roar: action === Act.Roar ? 1 : 0,
      reel: action === Act.Reel ? 1 : 0,
    };
    for (const [name, to] of Object.entries(turns)) {
      const chain = world.find(`warlord/${name}`)!, had = must(world.get(chain, og.IkChain)).weight;
      must(world.set(chain, og.IkChain, { weight: had + (to - had) * (1 - math.exp(-7 * dt)) }));
    }
    const back = w.act === Act.Slam ? Math.max(0, 1 - Math.abs(tick - w.since - 36) / 20) : 0;
    must(world.set(world.find("warlord/raise")!, og.IkChain, { weight: back * back * (3 - 2 * back) }));
    must(world.set(e, og.Transform, { position: { x, y: groundHeight(x, z), z }, quaternion: og.transform.fromHeading(w.heading) }));
    must(world.set(world.find("warlord/glow")!, og.PointLight, { intensity: w.act === Act.Fall ? 0 : w.enraged ? 26 : 8 }));
    must(world.set(e, Warlord, w));
  },
);

/** Where he stands, while there is a fight in him. */
export function warlordAt(world: World): { x: number; z: number } | null {
  const e = world.find("warlord")!, { came, fell } = must(world.get(e, Warlord));
  if (came === 0 || fell !== 0) return null;
  const { x, z } = must(world.get(e, og.Transform)).position;
  return { x, z };
}

export function warlordFacts(world: World) {
  const w = must(world.get(world.find("warlord")!, Warlord));
  const p = must(world.get(world.find("warlord")!, og.Transform)).position;
  return { warlordHp: Math.round(w.hp), warlordAct: w.act, warlordCame: w.came, warlordX: Number(p.x.toFixed(1)), warlordZ: Number(p.z.toFixed(1)), enraged: w.enraged ? 1 : 0 };
}
