// A release acceptance game (docs/release.md §3): a pixel-look platformer.
// A tilemap at map unit 8 whose tileset reads a chroma-keyed flipbook's
// #sheet, every tile colliding over its whole cell; a backdrop og.Sprite
// behind it; a layered og.Vfx glow in front of both; a runner og.Follow2D
// follows along the floor.
//
// The probe command `ray:x,y,dx,dy` casts og.physics.castRay into the
// world and stores the hit in the Ray resource, for `get:Ray`:
//
//   og run . --headless --commands "0.5:ray:20,60,0,-1;0.55:get:Ray;0.6:quit"
import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** World units a cell (the map's unit) and the level's size in cells (content/tiles/level.ts). */
export const CELL = 8;
export const MAP = { w: 24, h: 6 };
/** The floor's top: the map hangs from the origin, rows going down, the floor on its two bottom rows. */
const FLOOR = -CELL * (MAP.h - 2);
/** Sprite layers, back to front: the backdrop, the tiles, the runner, the glow. */
const BACKDROP = -20;
const TILES = 0;
const RUNNER = 10;
const GLOW = 20;

/** The last ray `ray:` cast: hit 1 or 0, where and how far. */
const Ray = defineResource("Ray", { casts: u32(), hit: u32(), x: f32(), y: f32(), distance: f32() });

/** The runner paces the floor so og.Follow2D has somewhere to go. */
const Pace = defineSystem("Pace", { writes: [og.Transform] }, (_q, time, world) => {
  const runner = world.find("runner");
  if (runner === null) return;
  const t = must(world.get(runner, og.Transform));
  const x = CELL * 2 + (CELL * 18) * (0.5 - 0.5 * Math.cos(time.elapsed * 0.4));
  must(world.set(runner, og.Transform, { position: { x, y: t.position.y, z: 0 } }));
});

function build(world: World): void {
  const cam = must(world.resource(og.Camera));
  cam.orthographic = true;
  // The whole level in view: its six rows and a cell of air above.
  cam.height = CELL * (MAP.h + 1);
  cam.position = { x: CELL * 4, y: -CELL * (MAP.h / 2 - 0.5), z: 50 };
  cam.background = { r: 0.1, g: 0.08, b: 0.14 };

  // The level: the tilemap's entity at the origin; its colliders come from the tiles.
  const level = must(og.load.tilemap(world, "base/tiles/level"));
  const ground = must(world.spawn({ name: "ground", position: { x: 0, y: 0, z: 0 } }));
  must(world.insert(ground, og.Tilemap, { map: level.map, layer: TILES, collision: true }));

  // The backdrop, behind everything, wide enough for the whole level.
  const sky = must(og.load.texture(world, "base/backdrop"));
  const back = must(world.spawn({ name: "backdrop", position: { x: (MAP.w * CELL) / 2, y: FLOOR + CELL * 2, z: 0 } }));
  must(world.insert(back, og.Sprite, { texture: sky, width: MAP.w * CELL, height: (MAP.w * CELL * 9) / 16, layer: BACKDROP }));

  // The runner, a plain quad on the floor, followed by the camera.
  const runner = must(world.spawn({ name: "runner", position: { x: CELL * 2, y: FLOOR, z: 0 } }));
  must(world.insert(runner, og.Sprite, { width: 1, height: 2, anchor: { x: 0.5, y: 0 }, color: { r: 0.95, g: 0.85, b: 0.3 }, layer: RUNNER }));
  must(world.insert(runner, og.Follow2D, { offset: { x: 0, y: CELL * 1.5 }, smoothTime: 0.2 }));

  // The glow on the floor's edge, drawn in the sprite order at GLOW: over the backdrop, the tiles and the runner.
  const ember = must(og.load.vfx(world, "base/fx/ember"));
  const glow = must(world.spawn({ name: "glow", position: { x: CELL * 4, y: FLOOR, z: 0 } }));
  must(world.insert(glow, og.Vfx, { asset: ember, startTick: world.tick, layered: true, layer: GLOW }));
}

export default og.game({
  tick: 60,
  seed: 1,
  systems: [Pace],
  commands: {
    ray: (world: World, args: readonly string[]) => {
      const [x, y, dx, dy] = (args[0] ?? "").split(",").map(Number);
      const hit = must(og.physics.castRay(world, { origin: { x: x!, y: y!, z: 0 }, direction: { x: dx!, y: dy!, z: 0 }, maxDistance: 200 }));
      const ray = must(world.resource(Ray));
      ray.casts += 1;
      ray.hit = hit ? 1 : 0;
      ray.x = hit ? hit.point.x : 0;
      ray.y = hit ? hit.point.y : 0;
      ray.distance = hit ? hit.distance : 0;
    },
  },
  start(world) {
    build(world);
  },
});
