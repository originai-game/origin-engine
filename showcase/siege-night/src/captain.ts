// The gate captain: moved relative to the orbiting camera (og.rig), a
// three-hit sword combo (og.Attack's moves and links), dodge rolls with
// i-frames, and a raised guard whose first instant parries (og.Guard), both
// paid from a stamina pool. His sword is a sweep (blows.ts): it cuts every
// raider in its arc at once, and each blow that lands holds his swing a beat.
import { bool, defineComponent, defineSystem, f32, math, og, u32, type Ability, type Entity, type World } from "@origingame/engine";
import { MOVES, ROLL_TICKS, SWEEPS } from "../lib/moves.ts";
import { Blow, strike } from "./blows.ts";
import { Engines } from "./engines.ts";
import { Horde, Raider } from "./horde.ts";
import { LAYER_BODIES, LAYER_WALL, LAYER_WORLD } from "./layers.ts";
import { must } from "./must.ts";
import { Ultimate } from "./ultimate.ts";

export const VIEW = "third-person-3d";

export const CAPTAIN = {
  health: 260, stamina: 100, staminaRegen: 24, dodgeCost: 22, parryCost: 12,
  speed: 5.6, guardSpeed: 1.8, rollSpeed: 8.2, iframeTicks: 26, comboWindow: 3.5, signalTicks: 34,
} as const;
/** The tag on him while a roll, a stagger or an uncancelable swing holds him: it blocks his abilities. */
const BUSY = "State.Busy";
const GUARD_UP = 1 / 3;
const GUARD_DOWN = 1 / 8;

export const Captain_ = defineComponent("Captain", {
  /** Raiders felled in one run of blows, and the seconds left to add to it. */
  streak: u32(0), streakTimer: f32(0),
  rollTicks: u32(0), rollX: f32(0), rollZ: f32(-1),
  facing: f32(Math.PI),
  lastSwing: u32(0), signal: u32(0),
  guarding: bool(false), busy: bool(false),
});

/** The graph's `action` values (content/anim/captain.ts). */
const enum Act { Move, Slash, Backslash, Heavy, Roll, Flinch, Guard, Ultimate, Signal, Fall }
const NAMES = ["slash", "backslash", "heavy"] as const;

function jointIndex(world: World, name: string): number {
  const anim = must(og.load.animation(world, "base/models/captain"));
  const at = anim.skinJoints[0]?.findIndex((n) => anim.nodes[n] === name) ?? -1;
  if (at < 0) throw new Error(`base/models/captain has no joint ${name}`);
  return at;
}

export function startCaptain(world: World): void {
  must(og.rig.defineInput(world, VIEW));
  const action = (name: string, label: string, bufferTicks: number, controls: string[]) =>
    must(og.input.defineAction(world, { name, label, actionMap: "gameplay", bufferTicks, bindings: controls.map((control) => ({ control })) }));
  action("attack", "Attack", 10, ["mouse.left", "KeyJ", "pad.x"]);
  action("heavy", "Heavy", 10, ["mouse.right", "KeyK", "pad.y"]);
  action("dodge", "Dodge", 8, ["Space", "KeyL", "pad.a"]);
  action("parry", "Parry", 6, ["KeyF", "KeyQ", "pad.rightBumper"]);

  const anim = must(og.load.animation(world, "base/models/captain"));
  const k = must(world.instantiate(must(og.load.gltf(world, "base/models/captain")), { name: "captain", position: { x: 0, y: 0, z: -9 }, quaternion: og.transform.fromHeading(Math.PI) }));
  must(world.insert(k, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  must(world.insert(k, og.AnimationGraph, { asset: must(og.load.animgraph(world, "base/anim/captain")) }));
  for (const foot of ["LeftFoot", "RightFoot"]) {
    const f = must(world.spawn({ name: `captain/${foot}`, parent: k }));
    must(world.insert(f, og.FootLock, { skeleton: k, foot: jointIndex(world, foot), groundReach: 0.35, pelvisDrop: 0.12, release: 0.12, maxDistance: 0.45 }));
  }
  must(world.insert(k, Captain_, {}));
  must(world.insert(k, og.Collider, { shape: "capsule", radius: 0.36, height: 1.1, offset: { x: 0, y: 0.91, z: 0 }, layers: LAYER_BODIES }));
  must(world.insert(k, og.CharacterController, { mass: 95, pushStrength: 900, stepHeight: 0.45, snapDistance: 0.35 }));
  must(world.insert(k, og.Health, { value: CAPTAIN.health, max: CAPTAIN.health }));
  must(world.insert(k, og.Hurt, { invulnerableTicks: 18, staggerTicks: 14, knockback: 2.5 }));
  must(world.insert(k, og.Guard, { parryTicks: 16, damageScale: 0.25, maxPoise: 90, poise: 90, poiseRegen: 22, poiseBreakTicks: 45 }));

  const sword = must(world.instantiate(must(og.load.gltf(world, "base/models/sword")), { name: "captain/sword", parent: k }));
  must(world.insert(sword, og.BoneAttachment, { bone: "RightHand", inheritScale: false }));

  const ring = must(world.spawn({ name: "captain/ring", parent: k }));
  must(world.insert(ring, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/captain-ring")), priority: 4, startTick: world.tick }));

  const move = (name: (typeof NAMES)[number], links: Entity[] = []) => {
    const m = must(world.spawn({ name: `move/${name}` }));
    const { damage: _, ...ticks } = MOVES[name];
    must(world.insert(m, og.AttackMove, { ...ticks, links }));
    return m;
  };
  const link = (name: string, act: string, to: Entity, open: number, close: number) => {
    const l = must(world.spawn({ name }));
    must(world.insert(l, og.AttackLink, { action: act, to, open, close }));
    return l;
  };
  const struck = (m: { startup: number; active: number }) => m.startup + m.active;
  const heavy = move("heavy");
  const back = move("backslash", [link("link/back-heavy", "attack", heavy, struck(MOVES.backslash), 42), link("link/back-heavy2", "heavy", heavy, struck(MOVES.backslash), 42)]);
  const slash = move("slash", [link("link/slash-back", "attack", back, struck(MOVES.slash), 36), link("link/slash-heavy", "heavy", heavy, struck(MOVES.slash), 36)]);
  must(world.insert(k, og.Attack, { starters: [link("link/start-slash", "attack", slash, 0, 0), link("link/start-heavy", "heavy", heavy, 0, 0)] }));

  const stamina = must(world.spawn({ name: "captain/stamina", parent: k, bare: true }));
  must(world.insert(stamina, og.Stat, { base: CAPTAIN.stamina }));
  const ability = (name: string, act: string, desc: Partial<Ability>) => {
    const a = must(world.spawn({ name, parent: k, bare: true }));
    must(world.insert(a, og.Ability, { owner: k, action: act, maxCharges: 1, charges: 1, blockTag: "State", ...desc }));
  };
  ability("captain/dodge", "dodge", { maxCharges: 2, charges: 2, rechargeTicks: 60, lockTicks: ROLL_TICKS, pool: stamina, cost: CAPTAIN.dodgeCost });
  ability("captain/parry", "parry", { rechargeTicks: 28, pool: stamina, cost: CAPTAIN.parryCost });

  must(og.rig.attach(world, k, { view: VIEW, fov: 58, distance: 6, polar: 1.28, azimuth: 0.12, shoulder: { x: 0.9, y: 0.15 }, eyeHeight: 1.6 }));
  must(world.set(k, og.OrbitCamera, { minDistance: 2.6, maxDistance: 9, minPolarAngle: 0.6, maxPolarAngle: 1.75, smoothTime: 0.08, collide: true, radius: 0.25, recoverTime: 0.25, collisionMask: LAYER_WORLD | LAYER_WALL }));
  must(world.resource(og.Camera)).near = 0.05;
}

/** The nearest raider ahead within reach, which a new swing turns to. */
function nearest(world: World, x: number, z: number, heading: number): number | null {
  const ahead = must(og.play.candidates(world, { from: { x, y: 0, z }, forward: { x: math.sin(heading), y: 0, z: math.cos(heading) }, range: 4.6, with: "Raider", limit: 12 }));
  const foe = ahead.find((c) => must(world.get(c.entity, Raider)).hp > 0);
  if (!foe) return null;
  const p = must(world.get(foe.entity, og.Transform)).position;
  return math.atan2(p.x - x, p.z - z);
}

export const Captain = defineSystem(
  "Captain",
  {
    reads: [og.Damaged, og.AbilityUsed, og.Input, og.OrbitCamera, og.AttackMove, og.Ability, og.Stat, og.Health, Raider, Horde, Ultimate, Engines],
    writes: [Captain_, Blow, og.Transform, og.Parent, og.CharacterController, og.Attack, og.Hurt, og.Guard, og.AnimationGraph, og.FootLock, og.Stat, og.PointerLock, og.Vfx],
    after: ["og.combat", "Cinderfall"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    const k = world.find("captain");
    if (k === null) return;
    og.rig.pointerLock(world, VIEW, false);
    const dt = time.scaledDt, moving = dt > 0;
    if (must(world.get(k, og.Health)).dead) {
      must(world.set(k, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
      must(og.anim.setParams(world, k, { speed: 0, action: Act.Fall, guard: 0 }));
      return;
    }
    const c = { ...must(world.get(k, Captain_)) };
    const t = must(world.get(k, og.Transform));
    const hurt = must(world.get(k, og.Hurt));
    const stamina = world.find("captain/stamina")!;
    const flinching = time.tick < hurt.staggeredUntil;
    const dir = og.rig.move(world, k, VIEW);
    const steering = dir.x * dir.x + dir.z * dir.z > 0.0225;

    for (const d of world.events(og.Damaged)) if (d.target === k) Object.assign(c, { rollTicks: 0, signal: 0 });
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability === world.find("captain/dodge")) {
        const heading = steering ? math.atan2(dir.x, dir.z) : c.facing;
        Object.assign(c, { rollTicks: ROLL_TICKS, rollX: math.sin(heading), rollZ: math.cos(heading), facing: heading, guarding: false, signal: 0 });
        must(world.set(k, og.Attack, { move: 0 as Entity }));
        must(world.set(k, og.Hurt, { invulnerableUntil: time.tick + CAPTAIN.iframeTicks }));
      } else if (used.ability === world.find("captain/parry")) {
        c.guarding = true;
        must(world.set(k, og.Attack, { move: 0 as Entity }));
      } else if (used.ability === world.find("captain/barrage")) c.signal = CAPTAIN.signalTicks;
    }
    const guard = must(world.get(k, og.Guard));
    if (c.guarding && (!og.input.isActionDown(world, "parry") || (guard.wasBlocking && !guard.blocking))) c.guarding = false;
    if (guard.blocking !== c.guarding) must(world.set(k, og.Guard, { blocking: c.guarding }));

    const horde = must(world.resource(Horde));
    if (horde.fell > 0) Object.assign(c, { streak: c.streak + horde.fell, streakTimer: CAPTAIN.comboWindow });
    else if (moving && c.streakTimer > 0) {
      c.streakTimer = Math.max(0, c.streakTimer - dt);
      if (c.streakTimer === 0) c.streak = 0;
    }
    const pool = must(world.get(stamina, og.Stat));
    if (moving && c.rollTicks === 0 && !c.guarding && pool.base < CAPTAIN.stamina) must(world.set(stamina, og.Stat, { base: Math.min(CAPTAIN.stamina, pool.base + CAPTAIN.staminaRegen * dt) }));

    const ultimate = must(world.resource(Ultimate));
    if (ultimate.cast !== 0) {
      Object.assign(c, { rollTicks: 0, guarding: false, signal: 0, facing: ultimate.heading });
      must(world.set(k, og.Attack, { move: 0 as Entity }));
    }
    const attack = must(world.get(k, og.Attack));
    let vx = 0, vz = 0, action = Act.Move;
    if (ultimate.cast !== 0) action = Act.Ultimate;
    else if (c.rollTicks > 0) {
      const elapsed = ROLL_TICKS - c.rollTicks;
      const speed = CAPTAIN.rollSpeed * (elapsed < 4 ? 0.55 : elapsed < 24 ? 1 : (ROLL_TICKS - elapsed) / 10);
      vx = c.rollX * speed;
      vz = c.rollZ * speed;
      action = Act.Roll;
      if (moving) c.rollTicks -= 1;
    } else if (flinching) action = Act.Flinch;
    else if (attack.move !== 0) {
      const which = NAMES.findIndex((n) => attack.move === world.find(`move/${n}`));
      const name = NAMES[which] ?? "slash";
      action = (Act.Slash + which) as Act;
      c.signal = 0;
      if (attack.swing !== c.lastSwing) {
        c.lastSwing = attack.swing;
        if (steering) c.facing = math.atan2(dir.x, dir.z);
        c.facing = nearest(world, t.position.x, t.position.z, c.facing) ?? c.facing;
      }
      const m = MOVES[name], sweep = SWEEPS[name];
      if (moving && attack.tick === m.startup) {
        const sword = world.find("captain/sword")!;
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/slash")), parent: sword, position: { x: 0, y: 1.05, z: 0 }, trailTarget: sword, priority: 3, pauseOnHitStop: true, solo: ["trail"], scale: name === "heavy" ? 1.2 : 1 }));
      }
      if (moving && attack.tick === m.startup + 3) strike(world, t.position, { ...sweep, damage: m.damage, dir: { x: math.sin(c.facing), z: math.cos(c.facing) } });
      if (attack.tick >= m.startup - 6 && attack.tick < m.startup + m.active) {
        const lunge = name === "heavy" ? 4 : 2.8;
        vx = math.sin(c.facing) * lunge;
        vz = math.cos(c.facing) * lunge;
      }
    } else if (c.signal > 0) {
      action = Act.Signal;
      if (moving) c.signal -= 1;
      if (c.signal > CAPTAIN.signalTicks - 2) { const aim = must(world.resource(Engines)); c.facing = math.atan2(aim.aimX - t.position.x, aim.aimZ - t.position.z); }
    } else {
      const pace = c.guarding ? CAPTAIN.guardSpeed : CAPTAIN.speed;
      vx = dir.x * pace;
      vz = dir.z * pace;
      if (steering && !c.guarding) c.facing = math.atan2(dir.x, dir.z);
    }

    const busy = ultimate.cast !== 0 || c.rollTicks > 0 || flinching || (attack.move !== 0 && !attack.cancelable);
    if (busy !== c.busy) {
      must(busy ? og.play.tagAdd(world, k, BUSY) : og.play.tagRemove(world, k, BUSY));
      c.busy = busy;
    }
    must(world.set(k, og.Transform, { quaternion: og.anim.turn(t.quaternion, c.facing, dt, action === Act.Move ? 16 : 27) }));
    const { velocity, grounded } = must(world.get(k, og.CharacterController));
    for (const foot of ["captain/LeftFoot", "captain/RightFoot"]) must(world.set(world.find(foot)!, og.FootLock, { weight: grounded && action === Act.Move ? 1 : 0 }));
    must(world.set(k, og.CharacterController, { move: { x: vx, y: 0, z: vz } }));
    const params = must(world.get(k, og.AnimationGraph)).params;
    const pace = action === Act.Move ? Math.round(og.anim.gaitSpeed(params[0] ?? 0, velocity, dt, 60, 1) * 20) / 20 : 0;
    const raised = params[2] ?? 0;
    const lift = raised + Math.max(-GUARD_DOWN, Math.min(GUARD_UP, (c.guarding ? 1 : 0) - raised));
    must(og.anim.setParams(world, k, { speed: pace, action: action === Act.Move && c.guarding && pace > 0 ? Act.Guard : action, guard: lift }));
    must(world.set(k, Captain_, c));
  },
);

export function captainFacts(world: World) {
  const k = world.find("captain");
  if (k === null) return {};
  const p = must(world.get(k, og.Transform)).position;
  const c = must(world.get(k, Captain_));
  return { captainX: Number(p.x.toFixed(2)), captainY: Number(p.y.toFixed(2)), captainZ: Number(p.z.toFixed(2)), captainHp: must(world.get(k, og.Health)).value, streak: c.streak, swings: must(world.get(k, og.Attack)).swing };
}
