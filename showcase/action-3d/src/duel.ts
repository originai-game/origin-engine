// The duel's outcome and its weight: every blow og.combat lands stops time
// for a moment, sparks and shakes the pad; a blade that meets the courtyard
// answers as its surface does; a parry rings; a death throws the body into
// its ragdoll and decides victory or defeat. Strikes are counted: the sword's
// swept volume meets each target (the revenant, stone, a crate) once a swing,
// a strike inside its target's i-frames takes nothing, the revenant dies once.
// A heavy swing's blow on the revenant cracks the flagstones under it
// (og.vfx, content/fx/hit.ts); its thud and the pad's jolt come on the
// effect's "impact" event.
import { bool, defineComponent, defineResource, defineSystem, f32, math, og, u32, type Vector3, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { fall } from "./bodies.ts";
import { STRIKE, SURFACE_STONE } from "./courtyard.ts";
import { must } from "./must.ts";

/** On what the knight's sword struck: its last swing there, plus one, and how often. */
const Struck = defineComponent("Struck", { swing: u32(0), hits: u32(0) });

/** The match, read by the HUD. */
export const Arena = defineResource("Arena", {
  foesAlive: u32(1),
  foesTotal: u32(1),
  victory: bool(false),
  defeat: bool(false),
  lastDamage: f32(0),
  parries: u32(0),
  postureBreaks: u32(0),
  /** Strikes on the revenant, those that took health, what they took, its deaths. */
  foeStruck: u32(0),
  foeBlows: u32(0),
  foeDealt: f32(0),
  foeDeaths: u32(0),
  /** Strikes on the knight or the revenant inside its i-frames, which took nothing. */
  shrugged: u32(0),
  /** The sword's strikes on the revenant and on stone, and strikes of a target its swing already struck. */
  swordOnFoe: u32(0),
  swordOnStone: u32(0),
  repeats: u32(0),
  /** The first tick the revenant, and the knight, could be hurt again, as the last tick left them. */
  foeOpenAt: u32(0),
  knightOpenAt: u32(0),
  /** Heavy blows that cracked the flagstones, and their impacts (og.VfxEvent "impact"). */
  cracks: u32(0),
  impacts: u32(0),
});

function burst(world: World, id: string, position: Vector3, scale = 1): void {
  must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, `base/vfx/cinematic-realism/${id}`)), position, scale, seed: world.tick, priority: 3 }));
}

export const Duel = defineSystem(
  "Duel",
  { reads: [og.Damaged, og.Parried, og.PoiseBroken, og.Died, og.HitEvent, og.Hurt, og.VfxEvent], writes: [Arena, Struck, og.Ragdoll, og.Vfx, og.Transform], after: ["Knight", "RevenantBrain"], state: "session", value: "playing" },
  (_q, _time, world) => {
    const arena = must(world.resource(Arena));
    const knight = world.find("knight");
    const foe = world.find("revenant-0");
    for (const hit of world.events(og.HitEvent)) {
      // A chunk that split away this tick is gone: what it was struck by goes with it.
      if (hit.owner === knight && hit.volume === world.find("knight/sword") && world.alive(hit.target)) {
        const last = world.has(hit.target, Struck) ? must(world.get(hit.target, Struck)) : { swing: 0, hits: 0 };
        if (last.swing === hit.swing + 1) arena.repeats += 1;
        must(world.insert(hit.target, Struck, { swing: hit.swing + 1, hits: last.hits + 1 }));
        if (hit.target === foe) arena.swordOnFoe += 1;
        if (hit.hurt === 0 && hit.surfaceTag === SURFACE_STONE) {
          arena.swordOnStone += 1;
          og.assert.reachable("the sword rings on stone");
        }
      }
      if (hit.hurt === 0) continue;
      if (world.tick < (hit.target === foe ? arena.foeOpenAt : hit.target === knight ? arena.knightOpenAt : 0)) {
        arena.shrugged += 1;
        og.assert.reachable("a strike inside its target's i-frames takes nothing");
      }
      if (hit.target !== foe) continue;
      arena.foeStruck += 1;
    }
    og.assert.always(arena.repeats === 0, "a swing strikes each target once", { repeats: arena.repeats });
    for (const d of world.events(og.Damaged)) {
      if (d.target === foe) {
        og.assert.reachable("the revenant takes damage");
        arena.foeBlows += 1;
        arena.foeDealt += d.amount;
      }
      const heavy = d.amount >= 35;
      arena.lastDamage = d.amount;
      // A swing's blow stops time for a moment; a knife, a cinder or a burn does not.
      if (d.move !== 0) og.time.hitStop(world, heavy ? 5 : 3);
      burst(world, d.target === knight ? "impact" : "impact-flesh", d.point);
      if (heavy && d.move !== 0 && d.target === foe) {
        const at = must(world.get(foe, og.Transform)).position;
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/hit")), position: { x: at.x, y: 0.01, z: at.z }, priority: 1 }));
        arena.cracks += 1;
      } else sound(world, heavy ? "hit-heavy" : "hit-flesh", 0.95);
      // The pad answers a blow on the knight heavily, his own blows lightly.
      must(og.input.rumble(world, d.target === knight ? { low: 0.7, high: 0.3, ms: 220 } : { low: 0.15, high: 0.35, ms: 90 }));
    }
    for (const e of world.events(og.VfxEvent)) {
      if (e.name !== "impact" || e.asset !== must(og.load.vfx(world, "base/fx/hit"))) continue;
      og.assert.always(Math.abs(e.time - 0.05) < 1e-3, "a crack's impact comes 0.05 s in", { time: e.time });
      arena.impacts += 1;
      og.assert.always(arena.impacts <= arena.cracks, "each crack lands once");
      og.assert.reachable("a heavy blow cracks the flagstones");
      sound(world, "hit-heavy", 1);
      must(og.input.rumble(world, { low: 0.5, high: 0.5, ms: 160 }));
    }
    for (const hit of world.events(og.HitEvent)) {
      const answer = hit.hurt === 0 ? og.play.surfaceResolve(world, hit.surfaceTag, STRIKE) : null;
      if (answer === null) continue;
      const { vfx = "", sound: cue = "", loudness = 0 } = answer;
      if (vfx !== "") must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, vfx)), position: hit.point, scale: 0.6, seed: world.tick }));
      if (cue !== "") must(og.audio.playFeedback(world, must(og.load.sound(world, cue)), { volume: 0.6 }));
      if (loudness > 0) must(og.ai.noise(world, { position: hit.point, loudness, source: hit.owner }));
    }
    for (const p of world.events(og.Parried)) {
      arena.parries += 1;
      og.time.hitStop(world, 6);
      let clash = { x: p.point.x, y: 1.25, z: p.point.z };
      if (knight !== null && foe !== null) {
        const kp = must(world.get(knight, og.Transform)).position;
        const fp = must(world.get(foe, og.Transform)).position;
        clash = { x: (kp.x + fp.x) * 0.5, y: 1.25, z: (kp.z + fp.z) * 0.5 };
      }
      must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/parry")), position: clash, scale: 1, seed: world.tick, priority: 3 }));
      sound(world, "hit-armor", 1);
      must(og.input.rumble(world, { high: 0.9, ms: 120 }));
    }
    for (const _ of world.events(og.PoiseBroken)) arena.postureBreaks += 1;
    for (const died of world.events(og.Died)) {
      const at = must(world.get(died.entity, og.Transform)).position;
      const from = died.source !== 0 ? must(world.get(died.source, og.Transform)).position : at;
      const dx = at.x - from.x;
      const dz = at.z - from.z;
      const n = Math.max(0.001, math.sqrt(dx * dx + dz * dz));
      fall(world, died.entity, { x: (dx / n) * 180, y: 90, z: (dz / n) * 180 });
      if (died.entity === knight) {
        arena.defeat = true;
        og.assert.reachable("the knight falls");
        continue;
      }
      arena.foeDeaths += 1;
      og.assert.always(arena.foeDeaths === 1, "the revenant dies once");
      arena.foesAlive = Math.max(0, arena.foesAlive - 1);
      if (arena.foesAlive === 0) arena.victory = true;
      sound(world, "revenant-death", 0.95);
      og.assert.reachable("the revenant dies");
    }
    if (foe !== null) arena.foeOpenAt = must(world.get(foe, og.Hurt)).invulnerableUntil;
    if (knight !== null) arena.knightOpenAt = must(world.get(knight, og.Hurt)).invulnerableUntil;
    og.assert.always(!(arena.victory && arena.defeat), "a duel ends in victory or defeat, never both");
  },
);

export function duelFacts(world: World) {
  const a = must(world.resource(Arena));
  return {
    foesAlive: a.foesAlive, victory: a.victory ? 1 : 0, defeat: a.defeat ? 1 : 0, lastDamage: a.lastDamage, parries: a.parries, postureBreaks: a.postureBreaks,
    foeStruck: a.foeStruck, foeBlows: a.foeBlows, foeDealt: a.foeDealt, foeDeaths: a.foeDeaths, shrugged: a.shrugged,
    swordOnFoe: a.swordOnFoe, swordOnStone: a.swordOnStone, repeats: a.repeats, cracks: a.cracks, impacts: a.impacts,
  };
}
