// The lantern-bearer: a platformer controller played from its seat's
// og.PlayerInput (src/input.ts). The dash and the slash are og.Ability
// charges; the slash's blade is an og.HitVolume that strikes on the attack
// clip's "hit" frame; its og.Health takes og.combat.damage and og.Hurt keeps
// the i-frames and the knock-back. Squash on landing and a flash on a hit
// are tweens; the sprite's state graph follows the controller.
import {
  og, defineComponent, defineEvent, defineSystem, Entity, i32, u32,
  CHARACTER_AIR_JUMPED, CHARACTER_JUMPED, CHARACTER_LANDED,
  type World,
} from "@origingame/engine";
import { texels } from "./art.ts";
import { burst, FxCue } from "./fx.ts";
import { freeOnRestart } from "./restart.ts";
import { BIT, BUTTON, Kept, LAYER, TEAM, must } from "./state.ts";

/** A runner: its seat, its facing, what it is doing, its abilities and blade, and the clip events it has played (hit frames, steps). */
export const Runner = defineComponent("CavernRunner", {
  seat: u32(),
  facing: i32(1),
  dashing: u32(),
  slashing: u32(),
  striking: u32(),
  hits: u32(),
  steps: u32(),
  dash: Entity(),
  slash: Entity(),
  blade: Entity(),
});

/** A runner went down: out of health, or fallen out of the level. */
/** Below this height a runner has fallen out of the cavern. */
const FLOOR = -3;

/** Whether a runner is down: fallen out of the cavern or out of health. A RunnerDown arrives the tick after, when it may be up again. */
export function isDown(world: World, runner: Entity): boolean {
  return must(world.get(runner, og.Transform)).position.y < FLOOR || must(world.get(runner, og.Health)).dead;
}

export const RunnerDown = defineEvent("CavernRunnerDown", { runner: Entity(), fell: u32() });

const TUNING = { hp: 5, maxSpeed: 6.8, jumpHeight: 4.3, timeToApex: 0.4, dashSpeed: 15, dashTicks: 10, dashRecharge: 34, slashTicks: 16, strikeTicks: 5, invulnTicks: 54, knockback: 9 };

/** The sprite graph's states in order: og.AnimationGraph.state is an index into it. */
const STATES = ["idle", "run", "rise", "fall", "land", "attack"] as const;

/** The hero's sprite states, driven by the controller's speed and the runner's actions. */
const SPRITE_GRAPH = {
  params: ["speed", "grounded", "vy", "attack", "land"],
  motions: {
    idle: { kind: "clip", clip: "idle" },
    run: { kind: "clip", clip: "run" },
    rise: { kind: "clip", clip: "rise" },
    fall: { kind: "clip", clip: "fall" },
    land: { kind: "clip", clip: "land", looping: false },
    attack: { kind: "clip", clip: "attack", looping: false },
  },
  layers: [
    {
      name: "base",
      entry: "idle",
      states: STATES.map((s) => ({ name: s, motion: s })),
      transitions: [
        { to: "attack", conditions: [{ param: "attack", op: "gt", value: 0.5 }] },
        { from: "attack", to: "fall", exit: 1, conditions: [{ param: "grounded", op: "lt", value: 0.5 }] },
        { from: "attack", to: "run", exit: 1, conditions: [{ param: "speed", op: "gt", value: 0.6 }] },
        { from: "attack", to: "idle", exit: 1, conditions: [{ param: "speed", op: "le", value: 0.6 }] },
        { from: "idle", to: "rise", conditions: [{ param: "grounded", op: "lt", value: 0.5 }, { param: "vy", op: "gt", value: 0.5 }] },
        { from: "run", to: "rise", conditions: [{ param: "grounded", op: "lt", value: 0.5 }, { param: "vy", op: "gt", value: 0.5 }] },
        { from: "idle", to: "fall", conditions: [{ param: "grounded", op: "lt", value: 0.5 }] },
        { from: "run", to: "fall", conditions: [{ param: "grounded", op: "lt", value: 0.5 }] },
        { from: "rise", to: "fall", conditions: [{ param: "vy", op: "le", value: 0.5 }] },
        { from: "rise", to: "idle", conditions: [{ param: "grounded", op: "gt", value: 0.5 }] },
        { from: "fall", to: "land", conditions: [{ param: "grounded", op: "gt", value: 0.5 }, { param: "land", op: "gt", value: 0.5 }] },
        { from: "fall", to: "run", conditions: [{ param: "grounded", op: "gt", value: 0.5 }, { param: "speed", op: "gt", value: 0.6 }] },
        { from: "fall", to: "idle", conditions: [{ param: "grounded", op: "gt", value: 0.5 }] },
        { from: "land", to: "run", conditions: [{ param: "speed", op: "gt", value: 0.6 }] },
        { from: "land", to: "idle", exit: 1, conditions: [{ param: "speed", op: "le", value: 0.6 }] },
        { from: "idle", to: "run", conditions: [{ param: "speed", op: "gt", value: 0.6 }] },
        { from: "run", to: "idle", conditions: [{ param: "speed", op: "le", value: 0.6 }] },
      ],
    },
  ],
  sprite: true,
} as const;

/** A runner for a seat, standing at (x, y): the first is named `hero`, the second `hero-2`. */
export function spawnRunner(world: World, seat: number, x: number, y: number): Entity {
  const px = texels(world);
  const sheet = must(og.load.flipbook(world, "base/sprites/hero"));
  const hero = must(world.spawn({ name: seat === 0 ? "hero" : `hero-${seat + 1}`, position: { x, y, z: 0 } }));
  must(world.insert(hero, og.Sprite, { width: sheet.frameWidth / px, height: sheet.frameHeight / px, layer: LAYER.hero, color: seat === 0 ? { r: 1, g: 1, b: 1 } : { r: 0.7, g: 0.9, b: 1 } }));
  must(world.insert(hero, og.Flipbook, { sheet: sheet.sheet, clip: og.anim.clip(sheet, "idle") }));
  const graph = must(og.anim.graph(world, SPRITE_GRAPH));
  freeOnRestart(world, { graph });
  must(world.insert(hero, og.AnimationGraph, { asset: graph }));
  must(world.insert(hero, og.Collider, { shape: "box", size: { x: 0.9, y: 2, z: 1 }, offset: { x: 0, y: 1, z: 0 }, layers: BIT.runner, mask: BIT.solid | BIT.oneWay | BIT.body | BIT.rubble | BIT.sensor }));
  must(world.insert(hero, og.PlatformerController, {
    maxSpeed: TUNING.maxSpeed, jumpHeight: TUNING.jumpHeight, timeToApex: TUNING.timeToApex,
    coyoteTime: 0.14, jumpBuffer: 0.05, airJumps: 1, oneWayMask: BIT.oneWay, mass: 60, pushStrength: 400,
  }));
  must(world.insert(hero, og.Health, { value: TUNING.hp, max: TUNING.hp }));
  must(world.insert(hero, og.Hurt, { invulnerableTicks: TUNING.invulnTicks, knockback: TUNING.knockback }));
  must(world.insert(hero, og.HurtVolume, { shape: "box", size: { x: 0.8, y: 1.8, z: 1 }, offset: { x: 0, y: 1, z: 0 }, team: TEAM.runners }));
  // The lantern it carries: a warm light with soft shadows.
  const lantern = must(world.spawn({ name: `${seat}/lantern`, parent: hero, position: { x: 0.55, y: 1.3, z: 0 } }));
  must(world.insert(lantern, og.Light2D, { color: { r: 1, g: 0.64, b: 0.28 }, intensity: 1.7, distance: 7.5, falloff: 1.5, castShadows: true }));
  const ability = (name: string, maxCharges: number, rechargeTicks: number, lockTicks: number) => {
    const e = must(world.spawn({ name: `${seat}/${name}`, parent: hero }));
    must(world.insert(e, og.Ability, { owner: hero, maxCharges, charges: maxCharges, rechargeTicks, lockTicks }));
    return e;
  };
  const dash = ability("dash", 1, TUNING.dashRecharge, 0);
  const slash = ability("slash", 1, TUNING.slashTicks, TUNING.slashTicks);
  // The blade: a box in front of the runner, striking foes' hurt volumes and the crates' and the rubble's colliders.
  const blade = must(world.spawn({ name: `${seat}/blade`, parent: hero, position: { x: 1, y: 1, z: 0 } }));
  must(world.insert(blade, og.HitVolume, { shape: "box", size: { x: 1.8, y: 1.6, z: 1 }, team: TEAM.runners, owner: hero, colliders: BIT.body | BIT.rubble }));
  must(world.insert(hero, Runner, { seat, dash, slash, blade }));
  for (const e of [hero, lantern, dash, slash, blade]) must(world.insert(e, Kept, {}));
  return hero;
}

/** The runner of a seat, if it is in the world. */
export function runnerOf(world: World, seat: number): Entity | null {
  return world.find(seat === 0 ? "hero" : `hero-${seat + 1}`);
}

/** What a seat's peer submitted for this tick (its og.PlayerInput). */
export function seatInput(world: World, seat: number): { x: number; y: number; buttons: number } {
  const e = world.find(`seat-${seat}`);
  return e === null ? { x: 0, y: 0, buttons: 0 } : must(world.get(e, og.PlayerInput));
}

/** Hurt a runner from a point (knocked away from it); false while its i-frames last or once it is down. */
export function hurtRunner(world: World, runner: Entity, amount: number, from: { x: number; y: number }): boolean {
  const feet = must(world.get(runner, og.Transform)).position;
  const nx = feet.x >= from.x ? -1 : 1;
  const struck = must(og.combat.damage(world, { target: runner, amount, point: { x: feet.x, y: feet.y + 1, z: 0 }, normal: { x: nx, y: -0.6, z: 0 } }));
  if (!struck) return false;
  must(og.tween.flash(world, { entity: runner, color: { r: 1, g: 0.25, b: 0.2 }, duration: 0.25 }));
  must(og.camera.shake(world, 0.35));
  must(og.time.hitStop(world, 4));
  burst(world, "hit", feet.x, feet.y + 1);
  og.assert.reachable("a runner is hurt");
  return true;
}

/** Every runner, from its seat's input: run, jump, drop, dash, slash. */
export const RunnerControl = defineSystem(
  "RunnerControl",
  {
    reads: [og.Health, og.CharacterEvent, og.FlipbookEvent],
    writes: [Runner, og.Transform, og.PlatformerController, og.Sprite, og.AnimationGraph, RunnerDown, FxCue, og.AbilityUsed],
    access: { read: [og.PlayerInput], write: [og.HitVolume, og.Ability] },
    state: "session",
    value: "playing",
  },
  (q, _t, world) => {
    const runners: Entity[] = [];
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) runners.push(a.entity(i));
    const landed = new Set<Entity>();
    const jumped = new Set<Entity>();
    for (const ev of world.events(og.CharacterEvent)) {
      if (ev.kind === CHARACTER_LANDED && ev.speed < -8) landed.add(ev.entity);
      if (ev.kind === CHARACTER_JUMPED || ev.kind === CHARACTER_AIR_JUMPED) jumped.add(ev.entity);
    }
    const struck = new Set<Entity>();
    const stepped = new Set<Entity>();
    for (const ev of world.events(og.FlipbookEvent)) {
      if (ev.name === "hit") struck.add(ev.entity);
      if (ev.name === "step") stepped.add(ev.entity);
    }

    for (const hero of runners) {
      const r = { ...must(world.get(hero, Runner)) };
      const pc = must(world.get(hero, og.PlatformerController));
      const feet = must(world.get(hero, og.Transform)).position;
      const input = seatInput(world, r.seat);
      const held = (b: number) => (input.buttons & b) !== 0;
      const run = Math.abs(input.x) > 0.15 ? input.x : 0;
      if (run !== 0 && r.dashing === 0 && r.slashing === 0) r.facing = run > 0 ? 1 : -1;

      if (held(BUTTON.dash) && r.dashing === 0 && og.abilities.ready(world, r.dash)) {
        must(og.abilities.use(world, r.dash));
        r.dashing = TUNING.dashTicks;
        burst(world, "poof", feet.x, feet.y + 0.8, r.facing < 0);
        must(og.camera.kick(world, { x: r.facing, y: 0, z: 0 }, 0.35));
        og.assert.reachable("a runner dashes");
      }
      let attack = 0;
      if (held(BUTTON.slash) && r.slashing === 0 && og.abilities.ready(world, r.slash)) {
        must(og.abilities.use(world, r.slash));
        r.slashing = TUNING.slashTicks;
        attack = 1;
        burst(world, "slash", feet.x + r.facing * 0.9, feet.y + 1, r.facing < 0);
      }
      // The blade strikes from the attack clip's "hit" frame for a few ticks, a new swing each slash.
      if (stepped.has(hero)) r.steps += 1;
      if (must(world.get(hero, og.AnimationGraph)).state === STATES.indexOf("attack")) og.assert.reachable("the runner's sprite graph plays its attack");
      if (struck.has(hero)) {
        r.hits += 1;
        r.striking = TUNING.strikeTicks;
        const blade = must(world.get(r.blade, og.HitVolume));
        must(world.set(r.blade, og.HitVolume, { swing: blade.swing + 1 }));
        og.assert.reachable("the slash's hit frame arms the blade");
      }
      must(world.set(r.blade, og.HitVolume, { active: r.striking > 0 }));
      must(world.set(r.blade, og.Transform, { position: { x: r.facing, y: 1, z: 0 } }));

      if (r.dashing > 0) {
        r.dashing -= 1;
        must(world.set(hero, og.PlatformerController, { run: r.facing, jump: false, down: false, velocityOp: "set", velocityArg: { x: r.facing * TUNING.dashSpeed, y: 0 } }));
      } else {
        const planted = r.slashing > 0 && pc.grounded;
        const jump = held(BUTTON.jump) || (held(BUTTON.jumpHeld) && pc.jumping);
        must(world.set(hero, og.PlatformerController, { run: planted ? 0 : run, jump, down: held(BUTTON.down) }));
      }
      if (r.slashing > 0) r.slashing -= 1;
      if (r.striking > 0) r.striking -= 1;

      if (landed.has(hero)) {
        burst(world, "dust", feet.x, feet.y);
        // As much squash as the look's motion takes (og.ArtMotion.squash).
        must(og.tween.squash(world, { entity: hero, duration: 0.18 }));
        og.assert.reachable("a hard landing squashes the runner");
      }
      if (jumped.has(hero)) must(og.tween.squash(world, { entity: hero, impact: { x: 0.8, y: 1.2 }, duration: 0.2 }));

      og.anim.setParams(world, hero, {
        speed: Math.abs(pc.velocity.x), grounded: pc.grounded ? 1 : 0, vy: pc.velocity.y, attack, land: landed.has(hero) ? 1 : 0,
      });
      must(world.set(hero, og.Sprite, { flipX: r.facing < 0 }));
      must(world.set(hero, Runner, r));
      const health = must(world.get(hero, og.Health));
      if (isDown(world, hero)) must(world.emit(RunnerDown, { runner: hero, fell: feet.y < FLOOR ? 1 : 0 }));
      og.assert.always(health.value <= TUNING.hp, "a runner's health stays within its maximum");
    }
  },
);

export function runnerFacts(world: World) {
  const hero = runnerOf(world, 0);
  if (hero === null) return { x: 0, y: 0, vx: 0, vy: 0, grounded: 0, hp: 0, dashing: 0, dashReady: 0, runners: 0, pose: -1, slashHits: 0, steps: 0 };
  const t = must(world.get(hero, og.Transform)).position;
  const pc = must(world.get(hero, og.PlatformerController));
  const r = must(world.get(hero, Runner));
  return {
    x: Number(t.x.toFixed(2)),
    y: Number(t.y.toFixed(2)),
    vx: Number(pc.velocity.x.toFixed(2)),
    vy: Number(pc.velocity.y.toFixed(2)),
    grounded: pc.grounded ? 1 : 0,
    hp: must(world.get(hero, og.Health)).value,
    dashing: r.dashing,
    dashReady: og.abilities.ready(world, r.dash) ? 1 : 0,
    runners: runnerOf(world, 1) === null ? 1 : 2,
    pose: must(world.get(hero, og.AnimationGraph)).state,
    slashHits: r.hits,
    steps: r.steps,
  };
}
