// The revenants: dead men in rusted mail who wake when they see the knight,
// roar, and hunt him over the courtyard's navmesh (content/ai/revenant.ts).
// In reach they swing their axes, a cleave or an overhead, telegraphed long
// enough to roll away from. A blow staggers them and shoves them back; a
// killing blow throws them, and their ragdoll falls among the crates.
import { og, math, defineSystem, type Entity, type World } from "@origingame/engine";
import { BODIES, HALF } from "./courtyard.ts";
import { body, fall, ragdoll, wield } from "./rig.ts";
import { sfx, play } from "./sfx.ts";
import { Fight, Revenant } from "./state.ts";
import { flat, heading, must, turn, yaw } from "./util.ts";

/** The moves' frame data, fitted to the Attack and Heavy_Hammer_Swing clips at the graph's speeds. */
export const CLEAVE = { startup: 48, active: 14, recovery: 30, damage: 14, volumes: 1 };
export const OVERHEAD = { startup: 68, active: 16, recovery: 22, damage: 22, volumes: 1 };
export const REVENANT = { health: 60, speed: 2.3, cooldown: 70, reach: 1.6 };

/** Where they stand at the start, and which way they face (all towards the knight's end). */
export const SPAWNS: readonly [number, number, number][] = [[-3.2, -5.6, 0.3], [3.6, -6.2, -0.4], [0.4, -9.2, 0]];

/** The graph's `action` values (content/anim/revenant.ts). */
const enum Act { Move, Cleave, Overhead, Flinch, Stagger, Scream }

export function buildRevenants(world: World): void {
  const nav = must(og.nav.load(world, "base/nav/courtyard"));
  const behaviour = must(og.ai.load(world, "base/ai/revenant"));
  const cleave = must(world.spawn({ name: "move/cleave" }));
  must(world.insert(cleave, og.AttackMove, { ...CLEAVE }));
  const overhead = must(world.spawn({ name: "move/overhead" }));
  must(world.insert(overhead, og.AttackMove, { ...OVERHEAD }));
  SPAWNS.forEach(([x, z, facing], i) => {
    const name = `revenant-${i}`;
    const b = body(world, "revenant", name, { x, y: 0, z }, facing);
    const e = b.entity;
    // A kinematic body the navmesh agent walks: the knight and the crates collide with it.
    must(world.insert(e, og.RigidBody, { kind: "kinematic" }));
    must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.36, height: 1.1, offset: { x: 0, y: 0.92, z: 0 }, layers: BODIES }));
    must(world.insert(e, og.HurtVolume, { shape: "capsule", radius: 0.42, height: 1.1, offset: { x: 0, y: 0.95, z: 0 }, team: 2 }));
    must(world.insert(e, og.Health, { value: REVENANT.health, max: REVENANT.health }));
    must(world.insert(e, og.Hurt, { invulnerableTicks: 8, staggerTicks: 30, knockback: 3.2 }));
    must(world.insert(e, og.NavAgent, { nav: nav.mesh, speed: REVENANT.speed, acceleration: 9, radius: 0.45, stopDistance: 0.2, slowRadius: 0.8, faceMovement: true, turnSpeed: 5, repathTicks: 20 }));
    must(world.insert(e, og.Perception, { sight: 18, fov: 150, eyeHeight: 1.6, team: 2, hearing: 10, memory: 6, occluderMask: 1 }));
    must(world.insert(e, og.AiAgent, { behaviour: behaviour.behaviour, thinkEveryTicks: 2 }));
    must(world.insert(e, Revenant, {}));
    ragdoll(world, b);
    // The axe: its head (the model's +Y) above the fist on the thumb side, gripped low on the haft.
    const axe = wield(world, b, "axe", `${name}/axe`, 0.52, { x: 0.5, y: 0.5, z: 0.5, w: 0.5 }, { x: -0.02, y: 0.08, z: 0.3 });
    must(world.insert(axe, og.HitVolume, { shape: "capsule", radius: 0.35, height: 0.9, offset: { x: 0, y: 0.45, z: 0 }, team: 2 }));
    must(world.insert(e, og.Attack, { volumes: [axe] }));
    sfx(world, e, "growl", ["revenant-growl"], { volume: 0.8, pitchJitter: 2 });
    sfx(world, e, "scream", ["revenant-scream"], { volume: 1, pitchJitter: 2 });
    sfx(world, e, "death", ["revenant-death"], { volume: 1 });
    sfx(world, e, "fall", ["body-fall"], { volume: 1 });
    sfx(world, e, "step", ["footstep"], { volume: 0.35, pitchJitter: 3, playbackRate: 0.8, maxVoices: 2 });
    sfx(world, e, "swing", ["swing-heavy"], { volume: 0.9, pitchJitter: 2, playbackRate: 0.85 });
  });
  // The music: low under the fight, from the first moment.
  const music = must(world.spawn({ name: "music" }));
  must(world.insert(music, og.AudioSource, { sound: must(og.load.sound(world, "base/sounds/music-combat")), bus: "music", loop: true, volume: 0.32, playing: true }));
}

function hold(world: World, e: Entity, action: Act, ticks: number): void {
  must(world.set(e, Revenant, { action, actionTicks: ticks }));
}

/** The revenants' bodies: their game actions, their strikes, their staggers, their deaths, their rest. */
export const Revenants = defineSystem("Revenants", {
  reads: [og.AiActionStarted, og.Damaged, og.Died, og.Attack, og.Perception, og.AnimationEvent],
  writes: [Revenant, og.NavAgent, og.AiAgent, og.Transform, og.Attack, og.AnimationGraph, og.Collider, og.Ragdoll, og.AudioEvent, og.Health, og.HurtVolume, Fight],
  after: ["og.combat"],
  state: "session",
  value: "playing",
}, (_q, time, world) => {
  const fight = must(world.resource(Fight));
  const knight = world.find("knight");
  if (knight === null) return;
  const kp = must(world.get(knight, og.Transform)).position;
  const moving = time.scaledDt > 0;

  for (const a of world.events(og.AiActionStarted)) {
    const r = must(world.get(a.entity, Revenant));
    if (r.dead) continue;
    if (a.name === "roar") {
      hold(world, a.entity, Act.Scream, 96);
      play(world, a.entity, "scream");
      fight.roars += 1;
    } else if (a.name === "strike") {
      const move = world.find(r.strikes % 3 === 2 ? "move/overhead" : "move/cleave")!;
      must(world.set(a.entity, og.Attack, { next: move }));
      must(world.set(a.entity, Revenant, { striking: true, ready: false, strikes: r.strikes + 1 }));
      must(world.set(a.entity, og.NavAgent, { seeking: false, drive: false }));
      play(world, a.entity, "growl");
      fight.strikes += 1;
    }
  }

  for (const d of world.events(og.Damaged)) {
    if (!world.has(d.target, Revenant)) continue;
    const heavy = d.move === world.find("move/charged");
    must(world.set(d.target, Revenant, { knockX: d.knockback.x * (heavy ? 1.6 : 1), knockZ: d.knockback.z * (heavy ? 1.6 : 1), knockTicks: heavy ? 16 : 9, striking: false }));
    hold(world, d.target, heavy ? Act.Stagger : Act.Flinch, heavy ? 48 : 30);
    og.ai.finish(world, d.target, false);
  }

  for (const died of world.events(og.Died)) {
    const e = died.entity;
    if (!world.has(e, Revenant)) continue;
    const r = must(world.get(e, Revenant));
    // Thrown the way the blow pushed, and up off the cobbles.
    const kx = r.knockX;
    const kz = r.knockZ;
    const n = Math.sqrt(kx * kx + kz * kz) || 1;
    fall(world, e, { x: (kx / n) * 260, y: 120, z: (kz / n) * 260 });
    must(world.set(e, Revenant, { dead: true, striking: false, knockTicks: 0 }));
    must(world.set(e, og.AiAgent, { active: false }));
    must(world.set(e, og.NavAgent, { seeking: false, drive: false }));
    must(world.set(e, og.Collider, { enabled: false }));
    must(world.set(e, og.Attack, { move: 0 as Entity, next: 0 as Entity }));
    must(world.remove(e, og.HurtVolume));
    play(world, e, "death");
    fight.kills += 1;
  }

  for (let i = 0; ; i++) {
    const e = world.find(`revenant-${i}`);
    if (e === null) break;
    const r = must(world.get(e, Revenant));
    const t = must(world.get(e, og.Transform));

    if (r.dead) {
      // At rest once the hips have lain still for half a second.
      if (r.settled) continue;
      const pose = must(og.physics.ragdollPose(world, e));
      const hips = pose[0];
      if (!hips) continue;
      const moved = Math.sqrt((hips.position.x - r.hipsX) ** 2 + (hips.position.y - r.hipsY) ** 2 + (hips.position.z - r.hipsZ) ** 2);
      const still = moving && moved < 0.002 ? r.still + 1 : moving ? 0 : r.still;
      if (still === 6) play(world, e, "fall");
      const settled = still >= 30;
      must(world.set(e, Revenant, { hipsX: hips.position.x, hipsY: hips.position.y, hipsZ: hips.position.z, still, settled }));
      if (settled) {
        fight.settled += 1;
        fight.restHeight = Math.max(fight.restHeight, Math.round(hips.position.y * 100));
      }
      continue;
    }
    if (!moving) continue;

    const attack = must(world.get(e, og.Attack));
    let { action, actionTicks, cooldown, knockTicks } = r;
    // A blow's shove: the agent's own drive is off while it lasts.
    if (knockTicks > 0) {
      const f = knockTicks / 12;
      const x = Math.max(-HALF + 0.6, Math.min(HALF - 0.6, t.position.x + r.knockX * f * time.scaledDt));
      const z = Math.max(-HALF + 0.6, Math.min(HALF - 0.6, t.position.z + r.knockZ * f * time.scaledDt));
      must(world.set(e, og.Transform, { position: { x, y: t.position.y, z } }));
      knockTicks -= 1;
    }
    if (actionTicks > 0) actionTicks -= 1;
    else if (action === Act.Flinch || action === Act.Stagger || action === Act.Scream) action = Act.Move;
    if (cooldown > 0) cooldown -= 1;

    let striking = r.striking;
    if (attack.move !== 0) {
      action = attack.move === world.find("move/overhead") ? Act.Overhead : Act.Cleave;
      // Square up to the knight through the wind-up.
      if (attack.phase === "startup") {
        const now = 2 * math.atan2(t.quaternion.y, t.quaternion.w);
        const want = heading(kp.x - t.position.x, kp.z - t.position.z);
        const d = turn(now, want);
        must(world.set(e, og.Transform, { quaternion: yaw(now + Math.max(-0.07, Math.min(0.07, d))) }));
      }
      if (attack.phase === "active" && attack.tick === (action === Act.Overhead ? OVERHEAD.startup : CLEAVE.startup)) play(world, e, "swing");
    } else if (striking && attack.next === 0) {
      // The strike ended (or a blow cut it): rest, then hunt again.
      striking = false;
      cooldown = REVENANT.cooldown;
      action = Act.Move;
      og.ai.finish(world, e, true, "strike");
    } else if (action === Act.Cleave || action === Act.Overhead) action = Act.Move;

    const stunned = action === Act.Flinch || action === Act.Stagger || knockTicks > 0;
    const busy = stunned || striking || action === Act.Scream;
    must(world.set(e, og.NavAgent, { drive: !busy }));
    must(world.set(e, Revenant, { action, actionTicks, cooldown, knockTicks, striking, ready: cooldown === 0 && !stunned }));

    // Reached: the navmesh brought it to within striking reach of the knight.
    if (!r.reached && flat(t.position, kp) < REVENANT.reach + 0.2) {
      must(world.set(e, Revenant, { reached: true }));
      fight.reached += 1;
    }

    const nav = must(world.get(e, og.NavAgent));
    const speed = busy ? 0 : Math.sqrt(nav.velocity.x * nav.velocity.x + nav.velocity.z * nav.velocity.z);
    must(world.set(e, og.AnimationGraph, { p0: speed, p1: action }));
  }

  for (const ev of world.events(og.AnimationEvent)) {
    if (ev.name === "step" && ev.dominant && world.has(ev.entity, Revenant)) play(world, ev.entity, "step");
  }
});
