// What a blow feels like: the hit stop that holds the world on contact, the
// camera's kick, blood and sparks where the steel met, the body's flash, the
// sound of it. Heavier blows hold longer and shake harder; a killing blow
// holds longest. Blows on crates and barrels knock them over.
import { og, defineSystem, type Entity, type World } from "@origingame/engine";
import { play } from "./sfx.ts";
import { Fight, Revenant } from "./state.ts";
import { must } from "./util.ts";

const FX = { flesh: "impact-flesh", sparks: "impact", slash: "slash", wood: "impact-wood", dust: "dust" } as const;

function fx(world: World, id: string, position: { x: number; y: number; z: number }, scale = 1): void {
  must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, `base/vfx/cinematic-realism/${id}`)), position, scale }));
}

/** The blow's weight: 0 light, 1 the backslash, 2 the charged slash, 3 a killing blow. */
function weight(world: World, move: Entity, health: number): number {
  if (health <= 0) return 3;
  if (move === world.find("move/charged")) return 2;
  if (move === world.find("move/backslash")) return 1;
  return 0;
}

export const Impact = defineSystem("Impact", {
  reads: [og.HitEvent, og.Damaged, Revenant, og.Time],
  writes: [og.Transform, og.Vfx, og.Model, og.AudioEvent, og.RigidBody, og.Velocity, Fight],
  after: ["og.combat", "Revenants"],
  state: "session",
  value: "playing",
}, (_q, time, world) => {
  const fight = must(world.resource(Fight));
  const knight = world.find("knight");

  // Steel on wood: the crate or barrel is knocked away from the blade.
  for (const hit of world.events(og.HitEvent)) {
    if (hit.hurt !== 0 || !world.has(hit.target, og.RigidBody)) continue;
    const push = 160;
    must(og.physics.applyImpulse(world, hit.target, { x: -hit.normal.x * push, y: 40, z: -hit.normal.z * push }, hit.point));
    fx(world, FX.wood, hit.point, 0.8);
    og.time.hitStop(world, 3);
    og.camera.shake(world, 0.2);
    fight.propHits += 1;
  }

  for (const d of world.events(og.Damaged)) {
    if (d.target === knight) {
      // The knight is struck: a hard stop, a heavy shake, his own flash, the clang and the grunt.
      must(og.time.hitStop(world, 7));
      og.camera.shake(world, 0.55);
      fx(world, FX.sparks, d.point, 0.9);
      // The flash mixes towards an unlit colour: on dark armour a little goes far, so the body keeps its form.
      must(og.tween.flash(world, { entity: d.target, color: { r: 0.7, g: 0.12, b: 0.06 }, amount: 0.045, duration: 0.12 }));
      play(world, d.target, "hurt");
      fight.playerHits += 1;
      if (fight.firstStruck === 0) fight.firstStruck = time.tick;
      fight.hitStops += 1;
      continue;
    }
    if (!world.has(d.target, Revenant)) continue;
    const w = weight(world, d.move, d.health);
    const stop = [5, 6, 11, 16][w]!;
    const shake = [0.32, 0.4, 0.62, 0.8][w]!;
    must(og.time.hitStop(world, stop));
    og.camera.shake(world, shake);
    fx(world, FX.flesh, d.point, w >= 2 ? 1.5 : 1.1);
    fx(world, FX.sparks, d.point, w >= 2 ? 0.9 : 0.6);
    if (w >= 2) fx(world, FX.slash, d.point, 1.2);
    must(og.tween.flash(world, { entity: d.target, color: { r: 1, g: 0.55, b: 0.3 }, amount: w >= 2 ? 0.07 : 0.045, duration: 0.1 }));
    play(world, d.target, "growl");
    // The hit itself: flesh for the lights, the crunch for the heavy and the kill.
    for (const sound of w >= 2 ? ["hit-heavy", "hit-flesh"] : ["hit-flesh"]) {
      const ev = world.find(`impact/${sound}`)!;
      must(world.set(ev, og.Transform, { position: d.point }));
      must(world.set(ev, og.AudioEvent, { trigger: true }));
    }
    fight.hits += 1;
    if (w >= 2) fight.heavyHits += 1;
    if (fight.firstHit === 0) fight.firstHit = time.tick;
    if (w === 2 && fight.firstHeavy === 0) fight.firstHeavy = time.tick;
    if (w === 3 && fight.firstKill === 0) fight.firstKill = time.tick;
    fight.hitStops += 1;
    og.assert.reachable("the knight's blade lands");
  }
});

/** The impact sounds, heard where each blow lands. */
export function buildImpacts(world: World): void {
  for (const [name, volume] of [["hit-flesh", 1], ["hit-heavy", 1.2]] as const) {
    const e = must(world.spawn({ name: `impact/${name}` }));
    must(world.insert(e, og.AudioEvent, {
      sounds: [must(og.load.sound(world, `base/sounds/${name}`))],
      volume, pitchJitter: 1.5, volumeJitter: 1, maxVoices: 4, spatial: true, refDistance: 3, maxDistance: 40,
    }));
  }
}
