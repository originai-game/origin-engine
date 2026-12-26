// The tiled terrain (content/terrain/world.ts) seen from four views, a
// second each, under one sun at a fixed exposure so views compare:
//
//   og run tests/fixtures/terrain-tiled --commands "wait:0.9;screenshot;wait:1;screenshot;wait:1;screenshot;wait:1;screenshot;wait:0.1;quit"
import { og, defineSystem } from "@origingame/engine";
import type { Vector3 } from "@origingame/engine";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/** Eye and target; a y of 0 is the ground there (the eye 2 m above it). */
const VIEWS: [Vector3, Vector3][] = [
  // Overview of the island.
  [{ x: 0, y: 1500, z: 1500 }, { x: 0, y: 40, z: 0 }],
  // Oblique over the tile corner at the origin.
  [{ x: -260, y: 320, z: 300 }, { x: 0, y: 60, z: 0 }],
  // Eye level, up the valley of a macro river.
  [{ x: -700, y: 0, z: -480 }, { x: -420, y: 0, z: -300 }],
  // A ridge above a settlement's plots.
  [{ x: -230, y: 45, z: -110 }, { x: -152, y: 0, z: -24 }],
];

const fly = defineSystem("Fly", { reads: [og.Terrain], writes: [og.Camera] }, (_query, time, world) => {
  const [from, to] = VIEWS[Math.min(VIEWS.length - 1, Math.floor(time.tick / 60))]!;
  const terrain = must(world.get(world.find("terrain")!, og.Terrain));
  const ground = (p: Vector3) =>
    must(og.terrain.sample(world, { data: terrain.data, origin: { x: 0, y: 0, z: 0 }, x: p.x, z: p.z })).height;
  const eye = { ...from, y: Math.max(from.y, ground(from) + 2) };
  const at = { ...to, y: to.y === 0 ? ground(to) : to.y };
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, at);
});

export default og.game({
  systems: [fly],
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/world"));
    const entity = must(world.spawn({ name: "terrain", position: { x: 0, y: 0, z: 0 } }));
    world.insert(entity, og.Terrain, { data: info.data });
    const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.45, y: -0.6, z: 0.65 }) }));
    must(world.insert(sun, og.DirectionalLight, { intensity: 0.87, castShadow: true }));
    const settings = must(world.resource(og.RenderSettings));
    settings.sky = true;
    settings.autoExposure = false;
  },
});
