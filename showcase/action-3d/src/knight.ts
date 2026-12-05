// The knight: a character controller moved relative to the orbit camera, a
// light-light-heavy sword combo (og.Attack) that lunges and turns onto the
// nearest revenant, a roll with i-frames that cancels a swing's recovery, and
// a flinch when struck. The animation graph follows: ground speed blends
// stance, walk and run; `action` plays the moves.
import { og, math, defineSystem, type Entity, type World } from "@origingame/engine";
import { BODIES, PROPS } from "./courtyard.ts";
import { body, ragdoll, wield } from "./rig.ts";
import { sfx, play } from "./sfx.ts";
import { Fight, Revenant } from "./state.ts";
import { flat, heading, must, turn, yaw } from "./util.ts";

/** The moves' frame data, in ticks at 60 Hz, fitted to the clips' strikes at the graph's speeds. */
export const SLASH = { startup: 17, active: 11, recovery: 16, damage: 18, volumes: 1, cancelOpen: 30, cancelClose: 44 };
export const BACKSLASH = { startup: 21, active: 12, recovery: 18, damage: 22, volumes: 1, cancelOpen: 35, cancelClose: 51 };
export const CHARGED = { startup: 42, active: 11, recovery: 24, damage: 40, volumes: 1, cancelOpen: 58, cancelClose: 77 };
const SLASH_LINK = { open: 12, close: 40 };
const BACKSLASH_LINK = { open: 16, close: 46 };

export const KNIGHT = { health: 160, run: 4.8, walk: 1.6, roll: 7.2, rollTicks: 40, iframes: 24 };
/** The roll as an ability: two charges, each back 90 ticks after it went, 16 ticks apart, 25 of the stamina pool a roll. */
export const ROLL = { maxCharges: 2, charges: 2, rechargeTicks: 90, lockTicks: 16, cost: 25 };
/** Stamina: its pool, what it regains a tick, and what each stack of a revenant's bleed holds back (at most 3, 4 s). */
export const STAMINA = { base: 100, regen: 0.25, bleed: 10, bleedStacks: 3, bleedTicks: 240 };
export const SPAWN = { x: 0, y: 0, z: 5 };

/** The graph's `action` values (content/anim/knight.ts). */
const enum Act { Move, Slash, Backslash, Charged, Roll, Flinch }

export function buildKnight(world: World): Entity {
  must(og.input.defineAction(world, { name: "move", label: "Move", kind: "axis2", bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { control: "pad.leftXY" }] }));
  must(og.input.defineAction(world, { name: "look", label: "Camera", kind: "axis2", bindings: [{ control: "mouse.xy" }, { control: "pad.rightXY", scale: 12 }, { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", scale: 10 }] }));
  must(og.input.defineAction(world, { name: "attack", label: "Attack", bufferTicks: 10, bindings: [{ control: "mouse.left" }, { control: "KeyJ" }, { control: "pad.x" }] }));
  must(og.input.defineAction(world, { name: "heavy", label: "Heavy attack", bufferTicks: 10, bindings: [{ control: "mouse.right" }, { control: "KeyK" }, { control: "pad.y" }] }));
  must(og.input.defineAction(world, { name: "dodge", label: "Roll", bufferTicks: 8, bindings: [{ control: "Space" }, { control: "KeyL" }, { control: "pad.a" }] }));
  must(og.input.defineAction(world, { name: "walk", label: "Walk", bindings: [{ control: "ShiftLeft" }, { control: "pad.leftStick" }] }));
  must(og.input.defineAction(world, { name: "use", label: "Use", bufferTicks: 4, bindings: [{ control: "KeyE" }, { control: "pad.b" }] }));

  const b = body(world, "knight", "knight", SPAWN, Math.PI);
  const k = b.entity;
  must(world.insert(k, og.Collider, { shape: "capsule", radius: 0.34, height: 1.1, offset: { x: 0, y: 0.89, z: 0 }, layers: BODIES }));
  must(world.insert(k, og.CharacterController, { mass: 85, pushStrength: 600, stepHeight: 0.25, snapDistance: 0.3 }));
  must(world.insert(k, og.HurtVolume, { shape: "capsule", radius: 0.38, height: 1.1, offset: { x: 0, y: 0.9, z: 0 }, team: 1 }));
  must(world.insert(k, og.Health, { value: KNIGHT.health, max: KNIGHT.health }));
  must(world.insert(k, og.Hurt, { invulnerableTicks: 18, staggerTicks: 20, knockback: 3.5 }));
  must(world.insert(k, og.Perceivable, { team: 1, eyeHeight: 1.5 }));
  ragdoll(world, b);
  // Stamina, and the roll that spends it (og.abilities): the Knight system uses it on a roll press.
  const stamina = must(world.spawn({ name: "stamina", parent: k, bare: true }));
  must(world.insert(stamina, og.Stat, { base: STAMINA.base }));
  const roll = must(world.spawn({ name: "roll", parent: k, bare: true }));
  must(world.insert(roll, og.Ability, { owner: k, ...ROLL, pool: stamina }));
  // Hands for the yard's things: the winch held, a barrel carried and thrown (og.systems.interact).
  must(world.insert(k, og.Interactor, { action: "use", range: 2.2, cone: 0.75, sight: true, sightMask: 1, rule: "centred", eye: { x: 0, y: 1.1, z: 0 } }));

  // The longsword in the right hand: its blade (the model's -Y) leaves the fist on the thumb side.
  const sword = wield(world, b, "sword", "knight/sword", 0.56, { x: -0.5, y: -0.5, z: 0.5, w: 0.5 }, { x: -0.02, y: 0.08, z: 0.42 });
  // The blade, in the sword model's units (its world scale is 0.56): from the guard to the tip, a little fat so a blow reads.
  must(world.insert(sword, og.HitVolume, { shape: "capsule", radius: 0.2, height: 1.2, offset: { x: 0, y: -0.25, z: 0 }, team: 1, colliders: PROPS }));

  const spawn = (name: string) => must(world.spawn({ name }));
  const slash = spawn("move/slash");
  const backslash = spawn("move/backslash");
  const charged = spawn("move/charged");
  const link = (name: string, action: string, to: Entity, w: { open: number; close: number }) => {
    const e = spawn(name);
    must(world.insert(e, og.AttackLink, { action, to, ...w }));
    return e;
  };
  must(world.insert(slash, og.AttackMove, { ...SLASH, links: [link("link/slash-backslash", "attack", backslash, SLASH_LINK), link("link/slash-charged", "heavy", charged, SLASH_LINK)] }));
  must(world.insert(backslash, og.AttackMove, { ...BACKSLASH, links: [link("link/backslash-charged", "attack", charged, BACKSLASH_LINK), link("link/backslash-charged-heavy", "heavy", charged, BACKSLASH_LINK)] }));
  must(world.insert(charged, og.AttackMove, { ...CHARGED }));
  must(world.insert(k, og.Attack, { starters: [link("link/slash", "attack", slash, { open: 0, close: 0 }), link("link/charged", "heavy", charged, { open: 0, close: 0 })], volumes: [sword] }));

  sfx(world, k, "swing-light", ["swing-light"], { pitchJitter: 2 });
  sfx(world, k, "swing-heavy", ["swing-heavy"], { pitchJitter: 1, volume: 1.1 });
  sfx(world, k, "step", ["footstep"], { volume: 0.45, pitchJitter: 3, volumeJitter: 3, maxVoices: 2 });
  sfx(world, k, "roll", ["roll"], { volume: 0.8 });
  sfx(world, k, "hurt", ["player-hurt", "hit-armor"], { volume: 1, maxVoices: 2 });

  // The camera: over the right shoulder, behind the knight, looking up the courtyard to the gate.
  must(world.insert(k, og.OrbitCamera, {
    target: { x: 0, y: 1.45, z: 0 }, shoulderOffset: { x: 0.55, y: 0.1 }, distance: 4.3, minDistance: 2.2, maxDistance: 7,
    azimuth: 0.18, polar: 1.36, minPolarAngle: 0.7, maxPolarAngle: 1.75, lookAction: "look", rotateSpeed: 1,
    smoothTime: 0.07, collide: true, radius: 0.25, recoverTime: 0.25, collisionMask: 1,
  }));
  const camera = must(world.resource(og.Camera));
  camera.fov = 55;
  camera.near = 0.05;
  return k;
}

/** The nearest standing revenant within `range` m, and within ~100° of `facing`. */
function quarry(world: World, at: { x: number; z: number }, facing: number, range: number): { x: number; z: number } | null {
  let best: { x: number; z: number } | null = null;
  let bestD = range;
  for (let i = 0; ; i++) {
    const e = world.find(`revenant-${i}`);
    if (e === null) break;
    if (must(world.get(e, Revenant)).dead) continue;
    const p = must(world.get(e, og.Transform)).position;
    const d = flat({ x: at.x, y: 0, z: at.z }, p);
    if (d < bestD && Math.abs(turn(facing, heading(p.x - at.x, p.z - at.z))) < 1.75) {
      best = p;
      bestD = d;
    }
  }
  return best;
}

function moveOf(world: World, e: Entity): Act {
  if (e === world.find("move/slash")) return Act.Slash;
  if (e === world.find("move/backslash")) return Act.Backslash;
  if (e === world.find("move/charged")) return Act.Charged;
  return Act.Move;
}

/**
 * The `duel` autopilot: what a player would press, decided from the fight.
 * It closes on the nearest revenant, opens with a slash and chains the
 * backslash and the charged slash inside their link windows (writing the
 * og.Attack's `next`, as the links would), rests between combos, and rolls
 * back and aside from a revenant whose blow is winding up close by.
 */
function autopilot(world: World, k: Entity, fight: { autoWait: number; rollTicks: number; dodges: number }, attack: { move: Entity; tick: number; phase: string; next: Entity; cancelable: boolean }, at: { x: number; y: number; z: number }, moving: boolean): { x: number; z: number; dodge: boolean } {
  if (moving && fight.autoWait > 0) fight.autoWait -= 1;
  let target: { x: number; z: number } | null = null;
  let bestD = 1e9;
  let threat: { x: number; z: number } | null = null;
  for (let i = 0; ; i++) {
    const e = world.find(`revenant-${i}`);
    if (e === null) break;
    if (must(world.get(e, Revenant)).dead) continue;
    const p = must(world.get(e, og.Transform)).position;
    const d = flat(at, p);
    if (d < bestD) { bestD = d; target = p; }
    const a = must(world.get(e, og.Attack));
    if (a.phase !== "startup" || d > 2.6) continue;
    // Late enough in the wind-up that the i-frames cover the blow.
    const startup = must(world.get(a.move, og.AttackMove)).startup;
    if (a.tick >= startup - 60) threat = p;
  }
  if (target === null) return { x: 0, z: 0, dodge: false };
  const dx = target.x - at.x;
  const dz = target.z - at.z;
  // Roll out of a wind-up from idle or the charged slash's recovery: away from it and to the side.
  const charged = world.find("move/charged")!;
  if (threat !== null && fight.dodges === 0 && fight.rollTicks === 0 && attack.cancelable && attack.next === 0 && (attack.move === 0 || attack.move === charged)) {
    const ax = at.x - threat.x;
    const az = at.z - threat.z;
    const n = Math.sqrt(ax * ax + az * az) || 1;
    return { x: ax / n, z: az / n, dodge: true };
  }
  const slash = world.find("move/slash")!;
  const backslash = world.find("move/backslash")!;
  if (attack.move === 0 && attack.next === 0) {
    if (bestD > 1.6) return { x: dx, z: dz, dodge: false };
    if (fight.autoWait === 0) must(world.set(k, og.Attack, { next: slash }));
    // A nudge toward it, so the knight faces it before the blow.
    return { x: (dx / bestD) * 0.15, z: (dz / bestD) * 0.15, dodge: false };
  }
  // Chain the combo while the revenant is in reach; steer each new swing onto it.
  const reach = bestD < 2.6;
  if (reach && attack.move === slash && attack.tick === SLASH_LINK.open + 8 && attack.next === 0) must(world.set(k, og.Attack, { next: backslash }));
  if (reach && attack.move === backslash && attack.tick === BACKSLASH_LINK.open + 10 && attack.next === 0) {
    must(world.set(k, og.Attack, { next: charged }));
    fight.autoWait = 40;
  }
  return { x: (dx / bestD) * 0.3, z: (dz / bestD) * 0.3, dodge: false };
}

/** The bleed's stacks on the knight (0: none applied), from the status the Knight system found (findBleed). */
export function bleedStacks(world: World): number {
  const at = must(world.resource(Fight)).bleedStatus;
  const s = at === 0 ? null : world.get(at, og.Status);
  return s !== null && s.ok && s.value.applied ? s.value.stacks : 0;
}

/** After a new stack, the merged bleed among the knight's children; it is gone once it runs out. */
function findBleed(world: World, k: Entity, fight: { bleedStatus: Entity; bleedScan: boolean }): void {
  if (fight.bleedScan) {
    fight.bleedScan = false;
    fight.bleedStatus = 0 as Entity;
    for (const c of world.children(k)) {
      const s = world.get(c, og.Status);
      if (s.ok && s.value.applied && s.value.kind === "bleed") fight.bleedStatus = c;
    }
  } else if (fight.bleedStatus !== 0 && !world.get(fight.bleedStatus, og.Status).ok) fight.bleedStatus = 0 as Entity;
}

/** A revenant's blow opens a bleed: a stack of it holds back STAMINA.bleed of the pool (og.Status, stacking). */
function bleed(world: World, k: Entity): void {
  const s = must(world.spawn({ parent: k, bare: true }));
  must(world.insert(s, og.Status, { kind: "bleed", stacking: "stack", stacks: 1, maxStacks: STAMINA.bleedStacks, ticks: STAMINA.bleedTicks }));
  const m = must(world.spawn({ parent: s, bare: true }));
  must(world.insert(m, og.Modifier, { stat: world.find("stamina")!, op: "add", amount: -STAMINA.bleed }));
}

/** Movement, facing, the roll and the graph's parameters. Runs after og.combat has played this tick's move. */
export const Knight = defineSystem("Knight", {
  reads: [og.Attack, og.AttackMove, og.OrbitCamera, og.Health, Revenant, og.Damaged, og.HitEvent, og.AnimationEvent, og.Transform],
  writes: [og.CharacterController, og.Transform, og.Attack, og.Hurt, og.AnimationGraph, og.AudioEvent, Fight, og.PostEffects, og.PointerLock, og.Ability, og.Stat, og.AbilityUsed, og.Status, og.Modifier, og.Parent],
  after: ["og.combat", "og.abilities"],
  state: "session",
  value: "playing",
}, (_q, time, world) => {
  const k = world.find("knight");
  if (k === null) return;
  const fight = must(world.resource(Fight));
  const lock = world.resource(og.PointerLock);
  if (lock.ok && !lock.value.wanted && og.input.device(world) !== "touch") lock.value.wanted = true;
  const health = must(world.get(k, og.Health));
  const cc = must(world.get(k, og.CharacterController));
  const t = must(world.get(k, og.Transform));
  const dt = time.scaledDt;
  if (health.dead) {
    must(world.set(k, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
    return;
  }
  const moving = dt > 0;
  const attack = must(world.get(k, og.Attack));

  // Stamina is its pool less what the bleed holds back, every tick; it comes back while he moves.
  const stamina = world.find("stamina")!;
  const pool = must(world.get(stamina, og.Stat));
  findBleed(world, k, fight);
  const stacks = bleedStacks(world);
  og.assert.always(pool.value === pool.base - STAMINA.bleed * stacks, "stamina is its pool less the bleed's stacks", { base: pool.base, value: pool.value });
  og.assert.always(stacks <= STAMINA.bleedStacks, "the bleed stacks to 3 at most");
  if (moving && pool.base < STAMINA.base) must(world.set(stamina, og.Stat, { base: Math.min(STAMINA.base, pool.base + STAMINA.regen) }));

  // Struck: a flinch, pushed back.
  for (const d of world.events(og.Damaged)) {
    if (d.target !== k) continue;
    fight.flinchTicks = 26;
    fight.rollTicks = 0;
    fight.hurtFlash = 0.35;
    must(world.set(k, og.CharacterController, { addVelocity: d.knockback }));
    bleed(world, k);
    fight.bleedScan = true;
  }

  // The input, turned by the camera's heading; or the autopilot's.
  let wx = 0;
  let wz = 0;
  let dodge = false;
  if (fight.autopilot) {
    const a = autopilot(world, k, fight, attack, t.position, moving);
    wx = a.x;
    wz = a.z;
    dodge = a.dodge;
  } else {
    const m = og.input.actionVector(world, "move");
    const orbit = must(world.get(k, og.OrbitCamera));
    const sa = math.sin(orbit.azimuth);
    const ca = math.cos(orbit.azimuth);
    wx = ca * m.x - sa * m.y;
    wz = -sa * m.x - ca * m.y;
  }
  const len = Math.sqrt(wx * wx + wz * wz);
  if (len > 1) { wx /= len; wz /= len; }
  const amount = Math.min(1, len);

  // A roll pressed while a swing cannot be cut is refused (the press waits its buffer for the window).
  if (attack.move !== 0 && !attack.cancelable && og.input.isActionJustPressed(world, "dodge")) fight.refused += 1;
  // The roll: from idle or a swing's cancel window, toward the input (else straight on), if a charge and the stamina allow it.
  const pressed = fight.rollTicks === 0 && fight.flinchTicks === 0 && attack.cancelable && cc.grounded && (dodge || og.input.consume(world, "dodge"));
  if (pressed && !og.abilities.use(world, world.find("roll")!).ok) fight.spent += 1;
  else if (pressed) {
    const dir = amount > 0.2 ? heading(wx, wz) : fight.facing;
    fight.rollTicks = KNIGHT.rollTicks;
    fight.rollX = math.sin(dir);
    fight.rollZ = math.cos(dir);
    fight.facing = dir;
    fight.dodges += 1;
    if (fight.firstDodge === 0) fight.firstDodge = time.tick;
    must(world.set(k, og.Attack, { move: 0 as Entity }));
    must(world.set(k, og.Hurt, { invulnerableUntil: time.tick + KNIGHT.iframes }));
    play(world, k, "roll");
  }

  const move = must(world.get(k, og.Attack));
  let vx = 0;
  let vz = 0;
  let action = Act.Move;
  if (fight.rollTicks > 0) {
    const n = KNIGHT.rollTicks - fight.rollTicks;
    const s = n < 4 ? KNIGHT.roll * 0.5 : n < 28 ? KNIGHT.roll : KNIGHT.roll * (KNIGHT.rollTicks - n) / 12;
    vx = fight.rollX * s;
    vz = fight.rollZ * s;
    action = Act.Roll;
    if (moving) fight.rollTicks -= 1;
  } else if (fight.flinchTicks > 0) {
    action = Act.Flinch;
    if (moving) fight.flinchTicks -= 1;
  } else if (move.move !== 0) {
    action = moveOf(world, move.move);
    const data = must(world.get(move.move, og.AttackMove));
    // A new swing turns onto the nearest revenant the knight faces (or the input).
    if (move.swing !== fight.lastSwing) {
      fight.lastSwing = move.swing;
      fight.swings += 1;
      // The combo's record: two bits a move, from the low end, the first 16 moves.
      if (fight.starts < 16) fight.seq += action << (2 * fight.starts);
      fight.starts += 1;
      if (amount > 0.2) fight.facing = heading(wx, wz);
      const q = quarry(world, t.position, fight.facing, 4);
      if (q) fight.facing = heading(q.x - t.position.x, q.z - t.position.z);
      // The same move again: one tick of locomotion so the graph starts its clip over.
      const g = must(world.get(k, og.AnimationGraph));
      if (g.p1 === action) action = Act.Move;
    }
    // The lunge: the body steps into the blow from late startup through the active frames.
    const q = quarry(world, t.position, fight.facing, 4);
    const close = q !== null && flat(t.position, { x: q.x, y: 0, z: q.z }) < 1.25;
    if (!close && move.tick >= data.startup - 8 && move.tick < data.startup + data.active) {
      const s = action === Act.Charged ? 4.2 : 2.6;
      vx = math.sin(fight.facing) * s;
      vz = math.cos(fight.facing) * s;
    }
    // The whoosh as the blade starts to cut.
    const phase = move.phase === "active" ? 2 : 1;
    if (phase === 2 && fight.lastPhase !== 2) play(world, k, action === Act.Charged ? "swing-heavy" : "swing-light");
    fight.lastPhase = phase;
  } else {
    fight.lastPhase = 0;
    const speed = og.input.isActionDown(world, "walk") ? KNIGHT.walk : KNIGHT.run;
    vx = wx * speed;
    vz = wz * speed;
    if (amount > 0.1) fight.facing = heading(wx, wz);
  }

  // Turn towards the facing: quick on the ground, held during a roll.
  const now = 2 * math.atan2(t.quaternion.y, t.quaternion.w);
  const rate = action === Act.Move ? 14 : 22;
  const step = turn(now, fight.facing);
  const yawNow = now + Math.max(-rate * dt, Math.min(rate * dt, step));
  must(world.set(k, og.Transform, { quaternion: yaw(yawNow) }));
  must(world.set(k, og.CharacterController, { move: { x: vx, y: 0, z: vz } }));

  const ground = Math.sqrt(cc.velocity.x * cc.velocity.x + cc.velocity.z * cc.velocity.z);
  must(world.set(k, og.AnimationGraph, { p0: action === Act.Move ? ground : 0, p1: action }));

  // Footfalls while moving on foot: of the clips blended, only the one weighing most of the layer sounds one.
  let dominant = 0;
  for (const ev of world.events(og.AnimationEvent)) {
    if (ev.entity !== k || ev.name !== "step") continue;
    fight.markers += 1;
    if (ev.dominant) {
      fight.dominantSteps += 1;
      dominant += 1;
    }
    og.assert.always(ev.weight <= 0.5 || ev.dominant, "a clip weighing most of its layer is dominant", { weight: ev.weight, dominant: ev.dominant });
    og.assert.sometimes(!ev.dominant && ev.weight > 0, "a footfall of the lighter clip fires too");
    if (ev.dominant && ground > 0.6) {
      play(world, k, "step");
      fight.steps += 1;
    }
  }
  og.assert.always(dominant <= 1, "one footfall a tick sounds at most", { dominant });

  // The red of a blow taken, fading.
  const post = must(world.resource(og.PostEffects));
  if (fight.hurtFlash > 0) {
    fight.hurtFlash = Math.max(0, fight.hurtFlash - time.dt);
    post.flash = fight.hurtFlash * 0.3;
    post.flashColor = { r: 0.45, g: 0.02, b: 0.01 };
  } else if (post.flash !== 0) post.flash = 0;
});
