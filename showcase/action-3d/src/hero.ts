// The knight: moved relative to the orbiting camera (og.rig) at his speed
// stat, a three-hit sword combo (og.Attack's moves and links), two dodge rolls
// with i-frames that come back one at a time and a raised guard whose first
// instant parries (og.Guard), both spent from a stamina pool (og.Ability,
// og.Stat) and refused while the knight is busy. A roll cuts a swing only in
// its cancel window.
import { bool, defineComponent, defineSystem, f32, math, og, u32, type Ability, type Entity, type World } from "@origingame/engine";
import { MOVES, ROLL_TICKS } from "../lib/moves.ts";
import { speed, VIGOUR } from "./afflictions.ts";
import { sound } from "./audio.ts";
import { HELD, spawnBody, wield } from "./bodies.ts";
import { LAYER_BODIES, LAYER_PROPS, LAYER_WORLD } from "./courtyard.ts";
import { must } from "./must.ts";
import { Revenant } from "./revenant.ts";
import { Signs } from "./signs.ts";
import { Ultimate } from "./ultimate.ts";

export const VIEW = "third-person-3d";

export const HERO_TUNING = {
  health: 150,
  stamina: 100,
  staminaRegen: 22,
  dodgeCost: 24,
  parryCost: 14,
  guardSpeed: 1.8,
  rollSpeed: 7.8,
  rolls: 2,
  rollRechargeTicks: 60,
  rollTicks: ROLL_TICKS,
  iframeTicks: 24,
  parryTicks: 18,
  comboWindow: 3.5,
} as const;

/** The tag on the knight while a roll, a stagger or an uncancelable swing holds him: it blocks his abilities. */
const BUSY = "State.Busy";

/** The knight's own state, read by the HUD. */
export const Hero = defineComponent("Hero", {
  combo: u32(0),
  comboTimer: f32(0),
  rollTicks: u32(0),
  rollX: f32(0),
  rollZ: f32(-1),
  facing: f32(Math.PI),
  lastSwing: u32(0),
  hurtFlash: f32(0),
  guarding: bool(false),
  busy: bool(false),
  /** The moves started, two bits each from the low end (1 slash, 2 backslash, 3 heavy), and how many. */
  moves: u32(0),
  started: u32(0),
  rolls: u32(0),
  /** Roll presses an uncancelable swing refused, and rolls that cut a swing. */
  refused: u32(0),
  cuts: u32(0),
});

/** The graph's `action` values (content/anim/knight.ts). */
/** How fast the guard layer's weight rises and falls, per tick. */
const GUARD_UP = 1 / 3;
const GUARD_DOWN = 1 / 8;

const enum Act { Move, Slash, Backslash, Heavy, Roll, Flinch, Guard, Ultimate }

function defineInputs(world: World): void {
  must(og.rig.defineInput(world, VIEW));
  const action = (name: string, label: string, bufferTicks: number, controls: string[]) =>
    must(og.input.defineAction(world, { name, label, actionMap: "gameplay", bufferTicks, bindings: controls.map((control) => ({ control })) }));
  action("attack", "Attack", 10, ["mouse.left", "KeyJ", "pad.x"]);
  action("heavy", "Heavy", 10, ["mouse.right", "KeyK", "pad.y"]);
  action("dodge", "Dodge", 8, ["Space", "KeyL", "pad.a"]);
  action("parry", "Parry", 6, ["KeyF", "KeyQ", "pad.rightBumper"]);
}

export function startHero(world: World): void {
  defineInputs(world);
  const k = spawnBody(world, "knight", "knight", { x: 0, y: 0, z: 3.2 }, Math.PI);
  must(world.insert(k, Hero, {}));
  must(world.insert(k, og.Collider, { shape: "capsule", radius: 0.34, height: 1.1, offset: { x: 0, y: 0.89, z: 0 }, layers: LAYER_BODIES }));
  must(world.insert(k, og.CharacterController, { mass: 85, pushStrength: 600, stepHeight: 0.25, snapDistance: 0.3 }));
  must(world.insert(k, og.HurtVolume, { shape: "capsule", radius: 0.4, height: 1.1, offset: { x: 0, y: 0.9, z: 0 }, team: 1 }));
  must(world.insert(k, og.Health, { value: HERO_TUNING.health, max: HERO_TUNING.health }));
  must(world.insert(k, og.Hurt, { invulnerableTicks: 16, staggerTicks: 16, knockback: 3 }));
  must(world.insert(k, og.Guard, { parryTicks: HERO_TUNING.parryTicks, damageScale: 0.3, maxPoise: 60, poise: 60, poiseRegen: 15, poiseBreakTicks: 50 }));
  must(world.insert(k, og.Perceivable, { team: 1, eyeHeight: 1.5 }));

  // The sword strikes hurt volumes, and the courtyard's stone, crates and barrels besides.
  const sword = wield(world, k, "sword", "knight/sword", { x: -0.02, y: 0.08, z: 0.42 }, { x: -0.5, y: -0.5, z: 0.5, w: 0.5 }, 0.56);
  must(world.insert(sword, og.HitVolume, { shape: "capsule", radius: 0.3, height: 1.4, offset: { x: 0, y: -0.25, z: 0 }, team: 1, owner: k, colliders: LAYER_WORLD | LAYER_PROPS }));
  // He guards with the blade: a parried or blocked blow is met on it.
  must(world.set(k, og.Guard, { volume: sword }));

  const move = (name: string, data: (typeof MOVES)[keyof typeof MOVES], links: Entity[] = []) => {
    const m = must(world.spawn({ name }));
    must(world.insert(m, og.AttackMove, { ...data, links }));
    return m;
  };
  const link = (name: string, action: string, to: Entity, open: number, close: number) => {
    const l = must(world.spawn({ name }));
    must(world.insert(l, og.AttackLink, { action, to, open, close }));
    return l;
  };
  // A link opens once its move has struck: an earlier press waits in the action's buffer, so a hasty one never skips a blow.
  const struck = (m: (typeof MOVES)[keyof typeof MOVES]) => m.startup + m.active;
  const heavy = move("move/heavy", MOVES.heavy);
  const backslash = move("move/backslash", MOVES.backslash, [link("link/back-heavy", "attack", heavy, struck(MOVES.backslash), 42), link("link/back-heavy2", "heavy", heavy, struck(MOVES.backslash), 42)]);
  const slash = move("move/slash", MOVES.slash, [link("link/slash-back", "attack", backslash, struck(MOVES.slash), 36), link("link/slash-heavy", "heavy", heavy, struck(MOVES.slash), 36)]);
  must(world.insert(k, og.Attack, { starters: [link("link/start-slash", "attack", slash, 0, 0), link("link/start-heavy", "heavy", heavy, 0, 0)], volumes: [sword] }));

  // Stamina pays for the roll and the guard.
  const stamina = must(world.spawn({ name: "knight/stamina", parent: k, bare: true }));
  must(world.insert(stamina, og.Stat, { base: HERO_TUNING.stamina }));
  const ability = (name: string, action: string, desc: Partial<Ability>) => {
    const a = must(world.spawn({ name, parent: k, bare: true }));
    must(world.insert(a, og.Ability, { owner: k, action, maxCharges: 1, charges: 1, blockTag: "State", ...desc }));
  };
  ability("knight/dodge", "dodge", { maxCharges: HERO_TUNING.rolls, charges: HERO_TUNING.rolls, rechargeTicks: HERO_TUNING.rollRechargeTicks, lockTicks: HERO_TUNING.rollTicks, pool: stamina, cost: HERO_TUNING.dodgeCost });
  ability("knight/parry", "parry", { rechargeTicks: 28, pool: stamina, cost: HERO_TUNING.parryCost });

  must(og.rig.attach(world, k, { view: VIEW, fov: 55, distance: 5.2, polar: 1.3, azimuth: 0.18, shoulder: { x: 0.85, y: 0.05 }, eyeHeight: 1.55 }));
  must(world.set(k, og.OrbitCamera, { minDistance: 2.4, maxDistance: 7, minPolarAngle: 0.7, maxPolarAngle: 1.75, smoothTime: 0.08, collide: true, radius: 0.25, recoverTime: 0.25, collisionMask: LAYER_WORLD }));
  must(world.resource(og.Camera)).near = 0.05;
}

function act(world: World, move: Entity): Act {
  if (move === world.find("move/slash")) return Act.Slash;
  if (move === world.find("move/backslash")) return Act.Backslash;
  if (move === world.find("move/heavy")) return Act.Heavy;
  return Act.Move;
}

export const Knight = defineSystem(
  "Knight",
  {
    reads: [og.Damaged, og.AbilityUsed, og.Input, og.OrbitCamera, og.AttackMove, og.Ability, og.Stat, og.Modifier, og.Status, og.Health, Revenant, Signs, Ultimate],
    writes: [Hero, og.Transform, og.Parent, og.CharacterController, og.Attack, og.Hurt, og.Guard, og.AnimationGraph, og.FootLock, og.Stat, og.PostEffects, og.PointerLock, og.Vfx],
    after: ["og.combat", "Cinderfall"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const k = world.find("knight");
    if (k === null) return;
    og.rig.pointerLock(world, VIEW, false);
    const dt = time.scaledDt;
    const moving = dt > 0;
    const hp = must(world.get(k, og.Health));
    if (hp.dead || og.play.tagHas(world, k, HELD)) {
      must(world.set(k, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
      return;
    }
    const hero = { ...must(world.get(k, Hero)) };
    const t = must(world.get(k, og.Transform));
    const hurt = must(world.get(k, og.Hurt));
    const stamina = world.find("knight/stamina")!;
    const flinching = time.tick < hurt.staggeredUntil;

    for (const d of world.events(og.Damaged)) {
      if (d.source === k) Object.assign(hero, { combo: hero.combo + 1, comboTimer: HERO_TUNING.comboWindow });
      if (d.target !== k) continue;
      hero.hurtFlash = 0.32;
      sound(world, "player-hurt", 0.9);
      // A blow breaks his roll and his combo; a burn's bite does neither.
      if (!d.overTime) Object.assign(hero, { rollTicks: 0, combo: 0, comboTimer: 0 });
    }

    const dir = og.rig.move(world, k, VIEW);
    const steering = math.sqrt(dir.x * dir.x + dir.z * dir.z) > 0.15;
    const swinging = must(world.get(k, og.Attack));
    const dodge = world.find("knight/dodge")!;
    if (og.input.isActionJustPressed(world, "dodge") && swinging.move !== 0 && !swinging.cancelable) hero.refused += 1;
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability === dodge) {
        hero.rolls += 1;
        if (swinging.move !== 0) {
          og.assert.always(swinging.cancelable, "a roll cuts a swing only in its cancel window", { tick: swinging.tick });
          hero.cuts += 1;
        }
        const heading = steering ? math.atan2(dir.x, dir.z) : hero.facing;
        Object.assign(hero, { rollTicks: HERO_TUNING.rollTicks, rollX: math.sin(heading), rollZ: math.cos(heading), facing: heading, guarding: false });
        must(world.set(k, og.Attack, { move: 0 as Entity }));
        must(world.set(k, og.Hurt, { invulnerableUntil: time.tick + HERO_TUNING.iframeTicks }));
        sound(world, "roll", 0.8);
      } else if (used.ability === world.find("knight/parry")) {
        hero.guarding = true;
        must(world.set(k, og.Attack, { move: 0 as Entity }));
        sound(world, "hit-armor", 0.7);
      }
    }
    const rolls = must(world.get(dodge, og.Ability));
    og.assert.always(rolls.charges <= rolls.maxCharges, "rolls never pass the most", { charges: rolls.charges });
    og.assert.sometimes(hero.rolls >= HERO_TUNING.rolls && rolls.charges === 0, "both rolls spent");
    // The guard stays up while the button is held, and drops when the poise breaks.
    const guard = must(world.get(k, og.Guard));
    if (hero.guarding && (!og.input.isActionDown(world, "parry") || (guard.wasBlocking && !guard.blocking))) hero.guarding = false;
    if (guard.blocking !== hero.guarding) must(world.set(k, og.Guard, { blocking: hero.guarding }));

    if (moving && hero.comboTimer > 0) {
      hero.comboTimer = Math.max(0, hero.comboTimer - dt);
      if (hero.comboTimer === 0) hero.combo = 0;
    }
    const pool = must(world.get(stamina, og.Stat));
    if (moving && hero.rollTicks === 0 && !hero.guarding && pool.base < HERO_TUNING.stamina) {
      must(world.set(stamina, og.Stat, { base: Math.min(HERO_TUNING.stamina, pool.base + HERO_TUNING.staminaRegen * dt) }));
    }

    // Cinderfall holds him where he stands.
    const ultimate = must(world.resource(Ultimate));
    if (ultimate.cast !== 0) {
      Object.assign(hero, { rollTicks: 0, guarding: false, facing: ultimate.heading });
      must(world.set(k, og.Attack, { move: 0 as Entity }));
    }
    const attack = must(world.get(k, og.Attack));
    let vx = 0;
    let vz = 0;
    let action = Act.Move;
    if (ultimate.cast !== 0) {
      action = Act.Ultimate;
    } else if (hero.rollTicks > 0) {
      const elapsed = HERO_TUNING.rollTicks - hero.rollTicks;
      const speed = HERO_TUNING.rollSpeed * (elapsed < 4 ? 0.55 : elapsed < 24 ? 1 : (HERO_TUNING.rollTicks - elapsed) / 10);
      vx = hero.rollX * speed;
      vz = hero.rollZ * speed;
      action = Act.Roll;
      if (moving) hero.rollTicks -= 1;
    } else if (flinching) {
      action = Act.Flinch;
    } else if (attack.move !== 0) {
      action = act(world, attack.move);
      if (attack.swing !== hero.lastSwing) {
        hero.lastSwing = attack.swing;
        if (hero.started < 16) hero.moves += (action << (2 * hero.started)) >>> 0;
        hero.started += 1;
        if (steering) hero.facing = math.atan2(dir.x, dir.z);
        // A new swing turns to the nearest foe within reach.
        const [foe] = must(og.play.candidates(world, { from: t.position, forward: og.transform.forward(t.quaternion), range: 5.5, with: "Revenant", limit: 1 }));
        if (foe) {
          const at = must(world.get(foe.entity, og.Transform)).position;
          hero.facing = math.atan2(at.x - t.position.x, at.z - t.position.z);
        }
        sound(world, action === Act.Heavy ? "swing-heavy" : "swing-light", 0.9);
      }
      const m = must(world.get(attack.move, og.AttackMove));
      if (moving && attack.tick === m.startup) {
        const asset = must(og.load.vfx(world, "base/vfx/cinematic-realism/slash"));
        const sword = world.find("knight/sword")!;
        must(og.vfx.spawn(world, {
          asset, parent: sword, position: { x: 0, y: -0.94, z: 0 },
          trailTarget: sword, priority: 2, pauseOnHitStop: true,
          solo: ["trail"], scale: action === Act.Heavy ? 1.15 : 1,
        }));
      }
      if (attack.tick >= m.startup - 6 && attack.tick < m.startup + m.active) {
        const lunge = action === Act.Heavy ? 3.8 : 2.4;
        vx = math.sin(hero.facing) * lunge;
        vz = math.cos(hero.facing) * lunge;
      }
    } else {
      const run = speed(world);
      const pace = hero.guarding ? HERO_TUNING.guardSpeed * (run / (VIGOUR.speed + VIGOUR.greaves)) : run;
      vx = dir.x * pace;
      vz = dir.z * pace;
      if (steering && !hero.guarding) hero.facing = math.atan2(dir.x, dir.z);
    }

    const busy = ultimate.cast !== 0 || hero.rollTicks > 0 || flinching || (attack.move !== 0 && !attack.cancelable);
    if (busy !== hero.busy) {
      must(busy ? og.play.tagAdd(world, k, BUSY) : og.play.tagRemove(world, k, BUSY));
      hero.busy = busy;
    }

    const rotation = og.anim.turn(t.quaternion, hero.facing, dt, action === Act.Move ? 16 : 27);
    must(world.set(k, og.Transform, { quaternion: rotation }));
    const { velocity, grounded } = must(world.get(k, og.CharacterController));
    const weight = grounded && action === Act.Move ? 1 : 0;
    for (const foot of ["knight/LeftFoot", "knight/RightFoot"]) {
      must(world.set(world.find(foot)!, og.FootLock, { weight }));
    }
    must(world.set(k, og.CharacterController, { move: { x: vx, y: 0, z: vz } }));
    // Keep contact jitter below the graph's marker resolution.
    const params = must(world.get(k, og.AnimationGraph)).params;
    const previous = params[0] ?? 0;
    const pace = action === Act.Move ? Math.round(og.anim.gaitSpeed(previous, velocity, dt, 60, 1) * 20) / 20 : 0;
    // The sword comes up in three ticks and goes down in eight.
    const raised = params[2] ?? 0;
    const lift = raised + Math.max(-GUARD_DOWN, Math.min(GUARD_UP, (hero.guarding ? 1 : 0) - raised));
    if (lift === 1) og.assert.reachable("the sword comes up to guard");
    // Walking with his guard up is its own gait.
    // The free hand takes a sign's gesture as quickly, and gives it back as slowly.
    const gesture = must(world.resource(Signs)).gesture;
    const signed = params[4] ?? 0;
    const signWeight = signed + Math.max(-GUARD_DOWN, Math.min(GUARD_UP, (gesture > 0 ? 1 : 0) - signed));
    must(og.anim.setParams(world, k, { speed: pace, action: action === Act.Move && hero.guarding && pace > 0 ? Act.Guard : action, guard: lift, sign: gesture, signWeight }));

    const post = must(world.resource(og.PostEffects));
    if (hero.hurtFlash > 0) {
      hero.hurtFlash = Math.max(0, hero.hurtFlash - time.dt);
      post.flash = hero.hurtFlash * 0.35;
      post.flashColor = { r: 0.48, g: 0.03, b: 0.02 };
    } else if (post.flash !== 0) post.flash = 0;
    must(world.set(k, Hero, hero));
  },
);

export function heroFacts(world: World) {
  const k = world.find("knight");
  if (k === null) return {};
  const t = must(world.get(k, og.Transform)).position;
  const hero = must(world.get(k, Hero));
  const hurt = must(world.get(k, og.Hurt));
  const guard = must(world.get(k, og.Guard));
  return {
    heroX: Number(t.x.toFixed(3)),
    heroY: Number(t.y.toFixed(3)),
    heroZ: Number(t.z.toFixed(3)),
    heroGrounded: must(world.get(k, og.CharacterController)).grounded ? 1 : 0,
    heroHp: must(world.get(k, og.Health)).value,
    heroStamina: Number(og.abilities.statValue(world, world.find("knight/stamina"), 0).toFixed(1)),
    heroCombo: hero.combo,
    heroInvulnerable: world.tick < hurt.invulnerableUntil ? 1 : 0,
    heroGuarding: guard.blocking ? 1 : 0,
    heroPoise: Number(guard.poise.toFixed(1)),
    heroBusy: og.play.tagHas(world, k, BUSY) ? 1 : 0,
    rolls: hero.rolls,
    rollCharges: og.abilities.view(world, world.find("knight/dodge")!)?.charges ?? 0,
    rollsRefused: hero.refused,
    rollCuts: hero.cuts,
    moves: hero.moves,
    movesStarted: hero.started,
    swings: must(world.get(k, og.Attack)).swing,
    swingIdle: must(world.get(k, og.Attack)).phase === "idle" ? 1 : 0,
  };
}
