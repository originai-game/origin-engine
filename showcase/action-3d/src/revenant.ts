// The Ashbound Revenant: it thinks with content/ai/revenant.ts (og.ai), walks
// the courtyard's baked navmesh (og.nav) and sees the knight through
// og.Perception. Its game actions are a roar and an axe strike (a cleave, and
// every third an overhead) whose wind-up glows; a parry or a broken posture
// (og.Guard's poise) staggers it out of whatever it was doing, and a parried
// revenant reels at a slower pace (its og.TimeGroup) until it recovers.
import { bool, defineComponent, defineSystem, Entity, f32, math, og, quat, str, u32, type Vector3, type World } from "@origingame/engine";
import { CLEAVE, OVERHEAD } from "../lib/moves.ts";
import { HELD, spawnBody, wield } from "./bodies.ts";
import { LAYER_BODIES, LAYER_WORLD } from "./courtyard.ts";
import { Afflictions, rattle, VIGOUR } from "./afflictions.ts";
import { sound } from "./audio.ts";
import { must } from "./must.ts";

/** Its tuning; `cooldown` is seconds of its own time between attacks, `reel` its pace while a parry staggers it. */
export const REVENANT = { health: 120, poise: 100, poiseRegen: 8, staggerTicks: 75, speed: 2.4, cooldown: 1.2, reel: 0.45 } as const;

/** The revenant's time group (og.TimeGroup). */
const GROUP = 1;
/** Its pace while a snare (Yrden's status) holds it. */
const SNARE_PACE = 0.45;

/** What the behaviour's checks read (`Revenant.ready`, `Revenant.striking`) and the HUD shows. */
export const Revenant = defineComponent("Revenant", {
  ready: bool(false),
  striking: bool(false),
  strikes: u32(0),
  action: u32(0),
  actionTicks: u32(0),
  cooldown: f32(0),
  dead: bool(false),
  phase: str(16, "dormant"),
  telegraph: Entity(),
});

/** The graph's `action` values (content/anim/revenant.ts). */
export const enum Act { Move, Cleave, Overhead, Flinch, Stagger, Scream }

export function startRevenant(world: World): void {
  const nav = must(og.nav.load(world, "base/nav/courtyard"));
  const brain = must(og.ai.load(world, "base/ai/revenant"));
  const at = og.nav.nearest(world, nav.mesh, { x: 0, y: 0, z: -2 }) ?? { x: 0, y: 0, z: -2 };
  const e = spawnBody(world, "revenant", "revenant-0", at, 0);
  const glow = must(world.spawn({ name: "revenant-0/telegraph", parent: e, position: { x: 0, y: 2.05, z: 0.4 } }));
  must(world.insert(glow, og.PointLight, { color: { r: 1, g: 0.18, b: 0.055 }, intensity: 0, distance: 2.8, radius: 0.45 }));
  must(world.insert(e, Revenant, { telegraph: glow }));
  // A kinematic body the navmesh agent walks: the knight and the props collide with it.
  must(world.insert(e, og.RigidBody, { kind: "kinematic" }));
  must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.38, height: 1.45, offset: { x: 0, y: 1.1, z: 0 }, layers: LAYER_BODIES }));
  must(world.insert(e, og.HurtVolume, { shape: "capsule", radius: 0.55, height: 1.55, offset: { x: 0, y: 1.12, z: 0 }, team: 2 }));
  must(world.insert(e, og.Health, { value: REVENANT.health, max: REVENANT.health }));
  // Blows neither interrupt nor move it (their knockback is the camera's kick, src/camera.ts); only a parry or its posture breaking staggers it, and Aard throws it back.
  must(world.insert(e, og.Hurt, { invulnerableTicks: 6, staggerTicks: 0, knockback: 2.2, applyKnockback: false }));
  must(world.insert(e, og.Guard, { maxPoise: REVENANT.poise, poise: REVENANT.poise, poiseRegen: REVENANT.poiseRegen, poiseBreakTicks: REVENANT.staggerTicks }));
  must(world.insert(e, og.NavAgent, { nav: nav.mesh, speed: REVENANT.speed, acceleration: 9, radius: 0.45, stopDistance: 0.2, slowRadius: 0.8, faceMovement: true, turnSpeed: 5, repathTicks: 20 }));
  must(world.insert(e, og.Perception, { sight: 18, fov: 150, eyeHeight: 1.95, team: 2, hearing: 10, memory: 6, occluderMask: LAYER_WORLD }));
  // It thinks once the duel starts and no cutscene holds it (RevenantBrain).
  must(world.insert(e, og.AiAgent, { behaviour: brain.behaviour, thinkEveryTicks: 2, active: false }));
  must(world.insert(e, og.TimeGroup, { group: GROUP }));

  const axe = wield(world, e, "axe", "revenant-0/axe", { x: -0.2285, y: 0.1146, z: 0.3893 }, { x: -0.3555, y: 0.3494, z: -0.7497, w: 0.4353 }, 0.78);
  must(world.insert(axe, og.HitVolume, { shape: "capsule", radius: 0.32, height: 1.25, offset: { x: 0, y: -0.2, z: 0 }, team: 2 }));
  const move = (name: string, data: typeof CLEAVE) => {
    const m = must(world.spawn({ name }));
    must(world.insert(m, og.AttackMove, data));
    return m;
  };
  move("move/cleave", CLEAVE);
  move("move/overhead", OVERHEAD);
  must(world.insert(e, og.Attack, { volumes: [axe] }));
}

/** The wind-up glow: it brightens through the move's startup and goes out as the axe falls. */
function telegraph(world: World, light: Entity, startup: number): void {
  og.tween.cancelEntity(world, light);
  must(og.tween.sequence(world, [
    { entity: light, component: og.PointLight, field: "intensity", from: 0, to: 2.2, duration: startup / 60, ease: "power2.in" },
    { entity: light, component: og.PointLight, field: "intensity", to: 0, duration: 0.2 },
  ]));
}

/** Stagger the revenant out of whatever it is doing for `ticks`: its og.Attack plays nothing until they pass (og.Hurt.staggeredUntil). */
export function stagger(world: World, e: Entity, ticks: number): void {
  const r = must(world.get(e, Revenant));
  if (r.dead) return;
  const until = Math.max(must(world.get(e, og.Hurt)).staggeredUntil, world.tick + ticks);
  must(world.set(e, og.Hurt, { staggeredUntil: until }));
  og.ai.finish(world, e, false);
  og.tween.cancelEntity(world, r.telegraph);
  must(world.set(r.telegraph, og.PointLight, { intensity: 0 }));
  must(world.set(e, Revenant, { striking: false, action: Act.Stagger, actionTicks: ticks, cooldown: REVENANT.cooldown }));
  sound(world, "revenant-growl", 0.9);
}

export const RevenantBrain = defineSystem(
  "RevenantBrain",
  {
    reads: [og.AiActionStarted, og.Parried, og.PoiseBroken, og.Died, og.Damaged, og.Perception, og.AttackMove, og.TimeGroup],
    writes: [Revenant, og.NavAgent, og.AiAgent, og.Transform, og.Attack, og.AnimationGraph, og.Collider, og.PointLight, og.Hurt, og.HurtVolume, og.TimeGroups, Afflictions, og.Status, og.Modifier, og.Parent],
    after: ["og.combat"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const e = world.find("revenant-0");
    const k = world.find("knight");
    if (e === null || k === null) return;
    const moving = time.scaledDt > 0;

    for (const a of world.events(og.AiActionStarted)) {
      if (a.entity !== e) continue;
      const r = must(world.get(e, Revenant));
      if (a.name === "roar") {
        must(world.set(e, Revenant, { action: Act.Scream, actionTicks: 96 }));
        sound(world, "revenant-scream", 1);
        og.assert.reachable("the revenant roars");
      } else if (a.name === "strike") {
        const overhead = r.strikes % 3 === 2;
        must(world.set(e, og.Attack, { next: world.find(overhead ? "move/overhead" : "move/cleave")! }));
        must(world.set(e, Revenant, { striking: true, ready: false, strikes: r.strikes + 1 }));
        telegraph(world, r.telegraph, (overhead ? OVERHEAD : CLEAVE).startup);
        sound(world, "revenant-growl", 0.75);
        og.assert.reachable("the revenant strikes");
      }
    }
    for (const p of world.events(og.Parried)) {
      if (p.attacker !== e) continue;
      stagger(world, e, must(world.get(e, og.Hurt)).staggeredUntil - time.tick);
      must(og.time.setGroupScale(world, GROUP, REVENANT.reel));
      og.assert.reachable("a parry staggers the revenant");
    }
    for (const b of world.events(og.PoiseBroken)) {
      if (b.entity !== e) continue;
      stagger(world, e, REVENANT.staggerTicks);
      og.assert.reachable("the revenant's posture breaks");
    }
    for (const d of world.events(og.Damaged)) {
      if (d.target === e && d.source !== 0) must(og.ai.threatAdd(world, e, d.source, d.amount));
    }
    for (const died of world.events(og.Died)) {
      if (died.entity !== e) continue;
      const r = must(world.get(e, Revenant));
      og.tween.cancelEntity(world, r.telegraph);
      must(world.set(r.telegraph, og.PointLight, { intensity: 0 }));
      must(world.set(e, Revenant, { dead: true, striking: false, ready: false, phase: "dead" }));
      must(world.set(e, og.AiAgent, { active: false }));
      must(world.set(e, og.NavAgent, { seeking: false, drive: false }));
      must(world.set(e, og.Collider, { enabled: false }));
      must(world.set(e, og.Attack, { move: 0 as Entity, next: 0 as Entity }));
      // Its hurt volume stays: a blade still meets the body, which takes nothing more.
    }

    const r = { ...must(world.get(e, Revenant)) };
    if (r.dead || !moving) return;
    const held = og.play.tagHas(world, e, HELD);
    if (must(world.get(e, og.AiAgent)).active === held) must(world.set(e, og.AiAgent, { active: !held }));
    const attack = must(world.get(e, og.Attack));
    const staggered = time.tick < must(world.get(e, og.Hurt)).staggeredUntil;
    if (r.actionTicks > 0) r.actionTicks -= 1;
    else if (r.action === Act.Flinch || r.action === Act.Stagger || r.action === Act.Scream) r.action = Act.Move;
    // Out of a stagger it moves at its own pace, or at Yrden's while the circle holds it.
    const own = og.abilities.statuses(world, e).some((st) => st.kind === "snared") ? SNARE_PACE : 1;
    if (!staggered && pace(world) !== own) must(og.time.setGroupScale(world, GROUP, own));
    r.cooldown = Math.max(0, r.cooldown - og.time.groupDt(world, e));

    if (attack.move !== 0) {
      r.action = attack.move === world.find("move/overhead") ? Act.Overhead : Act.Cleave;
      // Square up to the knight through the wind-up.
      if (attack.phase === "startup") {
        const t = must(world.get(e, og.Transform));
        const at = must(world.get(k, og.Transform)).position;
        const want = og.transform.face(t.position, { x: at.x, y: t.position.y, z: at.z });
        must(world.set(e, og.Transform, { quaternion: quat.slerp(t.quaternion, want, 0.12) }));
      }
      if (attack.phase === "active" && attack.tick === (r.action === Act.Overhead ? OVERHEAD : CLEAVE).startup) sound(world, "swing-heavy", 0.9);
      // The overhead's landing rattles a knight near it.
      const landed = overheadLanding(world);
      const at = must(world.get(k, og.Transform)).position;
      if (landed !== null && math.sqrt((at.x - landed.x) ** 2 + (at.z - landed.z) ** 2) < VIGOUR.rattleReach) {
        rattle(world);
        og.assert.reachable("the overhead's landing rattles the knight");
      }
    } else if (r.striking && attack.next === 0) {
      // The strike ended: rest, then hunt again.
      r.striking = false;
      r.cooldown = REVENANT.cooldown;
      r.action = Act.Move;
      og.ai.finish(world, e, true, "strike");
    } else if (r.action === Act.Cleave || r.action === Act.Overhead) r.action = Act.Move;

    const busy = staggered || r.striking || r.action === Act.Scream || r.action === Act.Stagger;
    r.ready = r.cooldown === 0 && !staggered;
    r.phase = staggered ? "stagger" : (og.ai.describe(world, e)?.state ?? r.phase);
    // Staggered, og.nav holds it (og.combat, by og.Hurt.staggeredUntil) and still slides it with what throws it back; a strike or a scream plants it.
    must(world.set(e, og.NavAgent, { drive: !(r.striking || r.action === Act.Scream) }));
    must(world.set(e, Revenant, r));
    const v = must(world.get(e, og.NavAgent)).velocity;
    const previous = must(world.get(e, og.AnimationGraph)).params[0] ?? 0;
    must(og.anim.setParams(world, e, { speed: busy ? 0 : og.anim.gaitSpeed(previous, v, time.scaledDt, 18, 1), action: r.action }));
  },
);

/** Where the overhead's axe meets the flagstones, on the tick it lands; null on every other tick. */
export function overheadLanding(world: World): Vector3 | null {
  const foe = world.find("revenant-0");
  if (foe === null) return null;
  const attack = must(world.get(foe, og.Attack));
  // The swing's last active tick, once: a hit stop holds the move's tick but passes no time.
  if (attack.move !== world.find("move/overhead") || attack.tick !== OVERHEAD.startup + OVERHEAD.active - 1 || og.time.groupDt(world, foe) === 0) return null;
  return must(world.get(foe, og.Transform)).position;
}

/** Its time group's pace: below 1 while a parry has it reeling. */
function pace(world: World): number {
  return must(world.resource(og.TimeGroups)).scales[GROUP] ?? 1;
}

export function revenantFacts(world: World) {
  const e = world.find("revenant-0");
  if (e === null) return {};
  const r = must(world.get(e, Revenant));
  const seen = must(world.get(e, og.Perception));
  const agent = must(world.get(e, og.NavAgent));
  const t = must(world.get(e, og.Transform)).position;
  return {
    foeHp: must(world.get(e, og.Health)).value,
    foeState: r.phase,
    foeSees: seen.sees ? 1 : 0,
    foeStrikes: r.strikes,
    foePoise: Number(must(world.get(e, og.Guard)).poise.toFixed(1)),
    foeX: Number(t.x.toFixed(3)),
    foeZ: Number(t.z.toFixed(3)),
    foeNavStatus: agent.status,
    foeThreat: og.ai.threatTop(world, e)?.threat ?? 0,
    foePace: Number(pace(world).toFixed(2)),
  };
}
