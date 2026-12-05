// The hero: input (the player's, or the attract route's until the player
// takes over), the controller, the clip it shows, its sword and its hurts.
import { og, CHARACTER_JUMPED, CHARACTER_LANDED } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { route } from "./route.ts";
import { Assets, HeroState, PLACE, Run, burst, must, place, position } from "./world.ts";

export const ACTIONS = ["move", "jump", "attack", "down"] as const;

export function defineInput(world: World): void {
  must(og.input.defineAction(world, {
    name: "move", label: "Run", kind: "axis",
    bindings: [{ negative: "KeyA", positive: "KeyD" }, { negative: "ArrowLeft", positive: "ArrowRight" }, { control: "pad.leftX" }],
    deadzone: 0.2,
  }));
  must(og.input.defineAction(world, {
    name: "jump", label: "Jump", bindings: [{ control: "Space" }, { control: "KeyW" }, { control: "ArrowUp" }, { control: "pad.a" }], bufferTicks: 6,
  }));
  must(og.input.defineAction(world, {
    name: "attack", label: "Attack", bindings: [{ control: "KeyJ" }, { control: "KeyX" }, { control: "pad.x" }], bufferTicks: 8,
  }));
  must(og.input.defineAction(world, {
    name: "down", label: "Drop", bindings: [{ control: "KeyS" }, { control: "ArrowDown" }, { control: "pad.down" }],
  }));
}

/** Seconds an attack holds the hero, and how far its blow reaches. The blow lands on the slash's `hit` frame. */
export const ATTACK = { length: 0.3, reach: 2.4 };

/**
 * The hero's states by its sheet's clip names (a GraphDesc.sprite graph):
 * the graph picks the clip from the controller's motion, and a slash plays
 * out whole before it hands back. State indices are their order here.
 */
export const HERO_STATE = { idle: 0, run: 1, rise: 2, fall: 3, land: 4, attack: 5 } as const;
export const HERO_GRAPH = {
  params: ["speed", "grounded", "vy", "attack", "land"],
  motions: {
    idle: { kind: "clip", clip: "idle" }, run: { kind: "clip", clip: "run" }, rise: { kind: "clip", clip: "rise" },
    fall: { kind: "clip", clip: "fall" }, land: { kind: "clip", clip: "land", looping: false }, attack: { kind: "clip", clip: "attack", looping: false },
  },
  layers: [{
    name: "base", entry: "idle",
    states: (["idle", "run", "rise", "fall", "land", "attack"] as const).map((s) => ({ name: s, motion: s })),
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
  }],
  sprite: true,
} as const;

/** Reads this tick's input into HeroState: the route's while the demo runs. */
function readInput(world: World, hero: Entity, dt: number): void {
  const h = must(world.resource(HeroState));
  const run = must(world.resource(Run));
  const player = og.input.actionValue(world, "move") !== 0 || ACTIONS.some((a) => og.input.isActionDown(world, a));
  if (run.demo && player) {
    run.demo = false;
    og.assert.reachable("player took the hero");
  }
  if (run.demo) {
    const r = route(world, hero, dt);
    h.run = r.run;
    h.jump = r.jump;
    h.attackPressed = r.attack;
    h.down = false;
  } else {
    h.run = og.input.actionValue(world, "move");
    h.jump = og.input.isActionDown(world, "jump");
    h.attackPressed = og.input.consume(world, "attack");
    h.down = og.input.isActionDown(world, "down");
  }
}

/** Takes a hit from x: knocked away, flashed red, guarded a moment; at 0 hp back to the checkpoint. */
export function hurtHero(world: World, fromX: number, power = 1): void {
  const h = must(world.resource(HeroState));
  const run = must(world.resource(Run));
  const hero = world.find("hero");
  if (hero === null || h.guard > 0) return;
  const p = position(world, hero);
  run.hurt++;
  h.hp = Math.max(0, h.hp - power);
  h.guard = 1.1;
  h.attack = -1;
  const away = p.x < fromX ? -1 : 1;
  must(world.set(hero, og.PlatformerController, { addVelocity: { x: away * 7, y: 7 } }));
  must(og.tween.flash(world, { entity: hero, color: { r: 1, g: 0.25, b: 0.2 }, amount: 0.9, duration: 0.3 }));
  must(og.camera.shake(world, 0.35));
  og.assert.reachable("hero hurt");
  if (h.hp === 0) respawn(world, run.checkpointX);
}

/** Back on its feet at x, whole again. */
export function respawn(world: World, x: number): void {
  const h = must(world.resource(HeroState));
  const run = must(world.resource(Run));
  const hero = world.find("hero");
  if (hero === null) return;
  run.respawns++;
  h.hp = 5;
  h.guard = 1.2;
  place(world, hero, x, 5.05);
  const pc = must(world.get(hero, og.PlatformerController));
  must(world.set(hero, og.PlatformerController, { addVelocity: { x: -pc.velocity.x, y: -pc.velocity.y } }));
  burst(world, must(world.resource(Assets)).poof, x, 5.2);
}

/** The hero's tick: input to the controller, the attack, the clip, the brambles. Returns where the blow lands this tick, if it does. */
export function stepHero(world: World, dt: number): { x: number; y: number; dir: number } | null {
  const hero = world.find("hero");
  if (hero === null) return null;
  const h = must(world.resource(HeroState));
  const run = must(world.resource(Run));
  const a = must(world.resource(Assets));
  readInput(world, hero, dt);

  const pc = must(world.get(hero, og.PlatformerController));
  const p = position(world, hero);
  h.guard = Math.max(0, h.guard - dt);
  h.land = Math.max(0, h.land - dt);

  for (const e of world.events(og.CharacterEvent)) {
    if (e.entity !== hero) continue;
    if (e.kind === CHARACTER_JUMPED) {
      run.jumps++;
      og.assert.reachable("hero jumped");
    } else if (e.kind === CHARACTER_LANDED) {
      run.landings++;
      if (e.speed < -9) {
        h.land = 0.14;
        burst(world, a.dust, p.x, p.y);
      }
    }
  }

  // Its sheet's events: a step on each footfall of the run, the blade's bite on the slash's hit frame.
  let blow: { x: number; y: number; dir: number } | null = null;
  for (const e of world.events(og.FlipbookEvent)) {
    if (e.entity !== hero) continue;
    if (e.name === "step") {
      run.steps++;
      og.assert.reachable("the hero steps");
    } else if (e.name === "hit") {
      run.strikes++;
      blow = { x: p.x, y: p.y + 1, dir: h.facing };
      og.assert.reachable("the slash bites");
    }
  }

  // The attack: begun on a press, the slash with it; the graph plays the clip through,
  // and the next press waits until it has handed back.
  const graph = must(world.get(hero, og.AnimationGraph));
  let pressed = false;
  if (h.attackPressed && h.attack < 0) {
    h.attack = 0;
    pressed = true;
    run.attacks++;
    burst(world, a.slash, p.x + h.facing * 0.9, p.y + 1.1, h.facing < 0);
  }
  if (h.attack >= 0) {
    h.attack += dt;
    if (h.attack >= ATTACK.length && graph.state !== HERO_STATE.attack) h.attack = -1;
  }

  // Attacking on the ground plants the feet.
  const planted = h.attack >= 0 && pc.grounded;
  const runInput = planted ? 0 : h.run;
  if (Math.abs(runInput) > 0.1 && h.attack < 0) h.facing = runInput > 0 ? 1 : -1;
  must(world.set(hero, og.PlatformerController, { run: runInput, jump: h.jump, down: h.down }));

  // The graph's parameters: it picks the clip; the run plays at the hero's pace.
  const speed = Math.abs(pc.velocity.x);
  if (graph.state === HERO_STATE.attack) og.assert.reachable("the hero's graph slashes");
  must(world.set(hero, og.AnimationGraph, {
    p0: speed, p1: pc.grounded ? 1 : 0, p2: pc.velocity.y, p3: pressed ? 1 : 0, p4: h.land > 0 ? 1 : 0,
    speed: graph.state === HERO_STATE.run ? Math.max(0.6, speed / 6) : 1,
  }));
  // Blinking while guarded.
  const blink = h.guard > 0 && Math.floor(h.guard * 16) % 2 === 0;
  must(world.set(hero, og.Sprite, { flipX: h.facing < 0, opacity: blink ? 0.35 : 1 }));

  // The brambles in the pit, and the fall past the map's bottom.
  if (p.x > PLACE.pitStart + 0.5 && p.x < PLACE.pitEnd - 0.5 && p.y < 3.2) {
    hurtHero(world, p.x);
    respawn(world, p.x < (PLACE.pitStart + PLACE.pitEnd) / 2 ? PLACE.pitStart - 1.5 : PLACE.pitEnd + 1.5);
    og.assert.reachable("brambles");
  } else if (p.y < -4) respawn(world, run.checkpointX);
  return blow;
}
