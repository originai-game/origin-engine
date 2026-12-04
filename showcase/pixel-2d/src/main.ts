// Emberwood, the engine's pixel-art showcase (project.ts): the world is
// built from the level's objects (src/build.ts); one system runs the hero,
// the foes and the pickups each tick, in that order.
import { og, defineSystem } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { build } from "./build.ts";
import { Slime, stepGuardian, stepSlimes } from "./foes.ts";
import { defineInput, stepHero } from "./hero.ts";
import { stepPickups } from "./pickups.ts";
import { Assets, GuardianState, HeroState, Home, Run, must, position } from "./world.ts";

const Play = defineSystem("Pixel2dPlay", {
  // One system addresses the scene's entities by name: its query is not used.
  reads: [og.CharacterEvent, og.Skeleton2DEvent, og.Camera],
  writes: [
    Run, HeroState, GuardianState, Assets, Slime, Home,
    og.Transform, og.Parent, og.PlatformerController, og.Flipbook, og.Sprite, og.Skeleton2D,
    og.Vfx, og.Light2D,
  ],
}, (_q, time, world) => {
  const dt = time.scaledDt;
  const blow = stepHero(world, dt);
  const hero = world.find("hero");
  if (hero === null) return;
  const p = position(world, hero);
  const grounded = must(world.get(hero, og.PlatformerController)).grounded;
  stepSlimes(world, dt, blow, p);
  stepGuardian(world, dt, blow, { ...p, grounded });
  stepPickups(world, time.elapsed, p);
});

function facts(world: World) {
  const run = must(world.resource(Run));
  const h = must(world.resource(HeroState));
  const g = must(world.resource(GuardianState));
  const hero = world.find("hero");
  const p = hero === null ? { x: 0, y: 0 } : position(world, hero);
  const cam = must(world.resource(og.Camera)).position;
  return {
    embers: run.embers, emberCount: run.emberCount, kills: run.kills, slimes: run.slimes,
    attacks: run.attacks, hits: run.hits, jumps: run.jumps, hurt: run.hurt, respawns: run.respawns,
    shrine: run.shrine, awake: run.awake, slams: run.slams, won: run.won, demo: run.demo ? 1 : 0,
    hp: h.hp, x: p.x, y: p.y, camX: cam.x, camY: cam.y, guardianHp: g.hp, guardianState: g.state,
  };
}

export default og.game({
  tick: 60,
  seed: 7,
  resources: [Run, HeroState, GuardianState, Assets],
  systems: [Play, ...og.systems.cameras],
  facts,
  start(world) {
    defineInput(world);
    build(world);
  },
});
