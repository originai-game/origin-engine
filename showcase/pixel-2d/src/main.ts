// Emberwood, the engine's pixel-art showcase (project.ts): the world is
// built from the level's objects (src/build.ts); one system runs the hero,
// the foes and the pickups each tick, in that order.
import { og, defineSystem } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { build } from "./build.ts";
import { Slime, stepGuardian, stepSlimes } from "./foes.ts";
import { defineInput, stepHero } from "./hero.ts";
import { stepPickups } from "./pickups.ts";
import { stepRubble } from "./rubble.ts";
import { Assets, GuardianState, HeroState, Home, Ray, Run, TOP, must, position } from "./world.ts";

const Play = defineSystem("Pixel2dPlay", {
  // One system addresses the scene's entities by name: its query is not used.
  reads: [og.CharacterEvent, og.Skeleton2DEvent, og.FlipbookEvent, og.PixelDetached, og.Camera],
  writes: [
    Run, HeroState, GuardianState, Assets, Slime, Home,
    og.Transform, og.Parent, og.PlatformerController, og.Flipbook, og.Sprite, og.Skeleton2D,
    og.Vfx, og.Light2D, og.AnimationGraph, og.Tilemap, og.PixelTerrain,
  ],
}, (_q, time, world) => {
  const dt = time.scaledDt;
  const blow = stepHero(world, dt);
  const hero = world.find("hero");
  if (hero === null) return;
  const p = position(world, hero);
  const grounded = must(world.get(hero, og.PlatformerController)).grounded;
  stepRubble(world, blow);
  stepSlimes(world, dt, blow, p);
  stepGuardian(world, dt, blow, { ...p, grounded });
  stepPickups(world, time.elapsed, p);
  hud(world);
});

/** The embers gathered, top left, in the HUD's pixel font at twice its 12-pixel grid. */
function hud(world: World): void {
  const run = must(world.resource(Run));
  const a = must(world.resource(Assets));
  const text = `EMBERS ${run.embers}/${run.emberCount}`;
  must(og.render.text(world, { font: a.hud, text, screen: true, position: { x: 26, y: 50, z: 0 }, size: 24, color: { r: 0.08, g: 0.05, b: 0.1 } }));
  must(og.render.text(world, { font: a.hud, text, screen: true, position: { x: 24, y: 48, z: 0 }, size: 24, color: { r: 1, g: 0.82, b: 0.45 } }));
}

/** The tile id of a layer of the level at the world point (x, y); -1 empty. */
function tileAt(world: World, layer: string, x: number, y: number): number {
  const level = world.find("level");
  return level === null ? -1 : og.tilemap.getTile(world, level, layer, Math.floor(x), Math.floor(TOP - y));
}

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
    steps: run.steps, strikes: run.strikes, rubble: run.rubble, rubbleCleared: run.rubbleCleared, door: run.door,
    tileTexels: must(world.resource(Assets)).tileTexels, hudFont: og.load.fontInfo(world, must(world.resource(Assets)).hud).ok ? 1 : 0,
    heroState: hero === null ? -1 : must(world.get(hero, og.AnimationGraph)).state,
    // The earth tile under the hero's feet, and the arena wall's stone where its doorway opens.
    footing: tileAt(world, "earth", p.x, p.y - 0.05), wall: tileAt(world, "stone", 141.5, TOP - 16.5),
    hp: h.hp, x: p.x, y: p.y, camX: cam.x, camY: cam.y, guardianHp: g.hp, guardianState: g.state,
  };
}

export default og.game({
  tick: 60,
  seed: 7,
  resources: [Run, HeroState, GuardianState, Assets, Ray],
  systems: [Play, ...og.systems.cameras],
  facts,
  commands: {
    // `ray:x,y,dx,dy`: og.physics.castRay into the level; the hit is the Pixel2dRay resource (`get:Pixel2dRay`).
    ray: (world: World, args: readonly string[]) => {
      const [x, y, dx, dy] = (args[0] ?? "").split(",").map(Number);
      const hit = must(og.physics.castRay(world, { origin: { x: x!, y: y!, z: 0 }, direction: { x: dx!, y: dy!, z: 0 }, maxDistance: 60 }));
      const ray = must(world.resource(Ray));
      ray.casts++;
      ray.hit = hit ? 1 : 0;
      ray.x = hit ? hit.point.x : 0;
      ray.y = hit ? hit.point.y : 0;
    },
    // `wind:S`: og.Wind blows at S m/s.
    wind: (world: World, args: readonly string[]) => {
      must(world.resource(og.Wind)).speed = Number(args[0] ?? 8);
    },
  },
  commandHelp: {
    ray: { usage: "x,y,dx,dy", doc: "Cast og.physics.castRay into the level and keep the hit in Pixel2dRay." },
    wind: { usage: "[S]", doc: "og.Wind blows at S m/s (8, a fresh breeze): the ferns and bushes lean and sway." },
  },
  start(world) {
    defineInput(world);
    build(world);
  },
});
