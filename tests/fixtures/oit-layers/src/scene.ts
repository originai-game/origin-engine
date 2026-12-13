// Linked-list transparency (RenderOptions.transparency linkedList, 4 layers
// a pixel) at and past its layers, for frame review on a GPU. Fixed
// exposure; one frame a phase:
//
//   tick   0- 89  (1 s)    stacks submitted front to back
//   tick  90-149  (2 s)    the same stacks submitted back to front
//   tick 150-209  (3 s)    the front-to-back stacks, the camera panning
//   tick 210-239  (3.7 s)  still again, effects at low quality (large
//                          smoke at half resolution, composited after)
//   tick 240-     (4.1 s)  bloom on: the hue of the over-bright pair's halo
//
// The top row stacks 3 to 8 parallel strips (front red, then blue and
// green, each 45% opaque), tilted so that at the row's middle they lie
// 0.2 m apart in depth while their centres share one: the renderer sorts
// blended draws by their centres' depth (ties in submission order), so
// the second phase reverses the order their fragments arrive in. The
// strips are staggered, so up and down a column fewer of them overlap:
// across it, from under the 4 layers, through exactly 4, to 1 to 4 past
// them. A column must read the same in the first two frames: what a pixel
// resolves to may not depend on the order its fragments came in.
// The lower left pair puts an over-bright orange layer (300) behind blue
// ones: 2 quads (exact) and 6 (past the layers, weighted): their hue, and
// their halo's with bloom, should agree (OIT takes colours exposed, so only
// light past 64 times display white meets the weighted targets' limit). On the right, smoke in front of a fire and behind one, a
// post standing before the second for the half-resolution edge.
import { og, defineSystem } from "@origingame/engine";
import type { Color, Entity, GameDesc, Material, World } from "@origingame/engine";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

const STACKS = [3, 4, 5, 6, 7, 8];
const BRIGHT = [2, 6];
/** The strips' slope (depth over height) and their centres' rise. */
const SLOPE = 0.8;
const RISE = 0.25;
const ROW = 1.1;
const EYE = { x: 1.5, y: 0.3, z: 12 };
const RED = { r: 1, g: 0.1, b: 0.1 };
const BLUE = { r: 0.1, g: 0.3, b: 1 };
const GREEN = { r: 0.1, g: 1, b: 0.2 };
const ORANGE = { r: 1, g: 0.35, b: 0.05 };

/** The layer at index i of n (0 the back) of a stack: its colour. */
function tint(i: number, n: number): Color {
  return i === n - 1 ? RED : i % 2 === 0 ? BLUE : GREEN;
}

/** Every stack's strips and the bright pair's quads as set `set` ("a" or
 * "b"), each with a material of its own, made in the order its layers
 * are spawned: front to back (`a`) or back to front (`b`). Hidden until
 * the phase shows it. */
function stacks(world: World, set: "a" | "b") {
  const quad = must(og.render.planeGeometry(world, {}));
  const strip = must(og.render.planeGeometry(world, { height: 3.6 }));
  const tilt = Math.atan(SLOPE) / 2;
  const order = (n: number) => {
    const all = [...Array(n).keys()];
    return set === "a" ? all.reverse() : all;
  };
  const layer = (name: string, geometry: typeof quad, at: { x: number; y: number; z: number }, color: Color, extra: object, tilted: boolean) => {
    const material: Material = must(og.render.standardMaterial(world, { unlit: true, transparent: true, opacity: 0.45, color, ...extra }));
    const quaternion = tilted ? { x: Math.sin(tilt), y: 0, z: 0, w: Math.cos(tilt) } : { x: 0, y: 0, z: 0, w: 1 };
    const e = must(world.spawn({ name, position: at, quaternion }));
    must(world.insert(e, og.Mesh, { geometry, material, visible: set === "a" }));
  };
  STACKS.forEach((n, c) => {
    // Layer i (0 the back) at depth SLOPE * RISE * (i - mid) at the row.
    for (const i of order(n)) {
      const y = ROW - (i - (n - 1) / 2) * RISE;
      layer(`${set}/stack${n}/${i}`, strip, { x: -6 + 1.6 * c, y, z: 0 }, tint(i, n), {}, true);
    }
  });
  BRIGHT.forEach((n, c) => {
    for (const i of order(n)) {
      const bright = i === 0 ? { color: ORANGE, emissive: ORANGE, emissiveIntensity: 300, opacity: 0.6 } : {};
      layer(`${set}/bright${n}/${i}`, quad, { x: -6 + 1.6 * c, y: -1.4, z: i * 0.2 }, BLUE, bright, false);
    }
  });
}

function show(world: World, set: "a" | "b", visible: boolean) {
  for (const n of STACKS) for (let i = 0; i < n; i++) must(world.set(world.find(`${set}/stack${n}/${i}`)!, og.Mesh, { visible }));
  for (const n of BRIGHT) for (let i = 0; i < n; i++) must(world.set(world.find(`${set}/bright${n}/${i}`)!, og.Mesh, { visible }));
}

const Phases = defineSystem("Phases", { writes: [og.Camera, og.Mesh, og.RenderSettings] }, (_q, time, world) => {
  const t = time.tick;
  if (t === 90) {
    show(world, "a", false);
    show(world, "b", true);
  }
  if (t === 150) {
    show(world, "b", false);
    show(world, "a", true);
  }
  const pan = t >= 150 && t < 210 ? (t - 150) * 0.02 : 0;
  const eye = { ...EYE, x: EYE.x + pan };
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, { x: eye.x, y: EYE.y, z: 0 });
  if (t === 210) must(world.resource(og.RenderSettings)).effectsQuality = "low";
  if (t === 240) must(world.resource(og.RenderSettings)).bloom = true;
});

/** The game at `antialias` (off or msaa4), its blended surfaces composited
 * by `transparency`, with `layers` a pixel in the lists. */
export function scene(antialias: "off" | "msaa4", transparency: "linkedList" | "weighted" = "linkedList", layers = 4): GameDesc {
  return {
    render: { antialias, transparency, transparencyLayers: layers },
    systems: [Phases],
    start(world) {
      const settings = must(world.resource(og.RenderSettings));
      settings.autoExposure = false;
      settings.sky = false;
      settings.bloom = false;
      const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.3, y: -0.6, z: -0.7 }) }));
      must(world.insert(sun, og.DirectionalLight, { intensity: 1 }));
      const box = must(og.render.boxGeometry(world, {}));
      const grey = must(og.render.standardMaterial(world, { color: { r: 0.01, g: 0.015, b: 0.04 }, roughness: 1 }));
      const wall = must(world.spawn({ name: "wall", position: { x: 1.5, y: 0, z: -1.5 }, scale: { x: 30, y: 16, z: 0.2 } }));
      must(world.insert(wall, og.Mesh, { geometry: box, material: grey }));
      const post = must(world.spawn({ name: "post", position: { x: 7.3, y: 0, z: 1.5 }, scale: { x: 0.25, y: 6, z: 0.25 } }));
      must(world.insert(post, og.Mesh, { geometry: box, material: grey }));
      stacks(world, "a");
      stacks(world, "b");
      const fire = must(og.load.emitter(world, "base/fx/fire"));
      const smoke = must(og.load.emitter(world, "base/fx/smoke"));
      const emit = (name: string, emitter: typeof fire, x: number, z: number): Entity => {
        const e = must(world.spawn({ name, position: { x, y: -1, z } }));
        must(world.insert(e, og.ParticleSystem, { emitter, seed: 7 }));
        return e;
      };
      // Smoke in front of the left fire, behind the right one.
      emit("fire/front-smoke", fire, 4.4, -0.4);
      emit("smoke/front", smoke, 4.4, 0.6);
      emit("fire/back-smoke", fire, 6.8, 0.6);
      emit("smoke/back", smoke, 6.8, -0.4);
    },
  };
}
