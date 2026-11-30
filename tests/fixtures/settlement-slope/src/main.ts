import { og, defineSystem } from "@origingame/engine";
import type { Vector3 } from "@origingame/engine";

// Views of the village: the street at eye level, a house on the steepest
// plot with its foundation and its steps down along the facade, from
// above, then the three-storey house: its ground floor, the storey above,
// its stair well from the first floor and its top floor; then the west road:
// at eye level, along its cut slope, its verge close up and its lamps at
// dusk (`ground`: each y is metres above the ground there).
const VIEWS = [
  { eye: { x: 93, y: 23.4, z: 30 }, at: { x: 84, y: 24, z: -8 }, name: "street" },
  { eye: { x: 17, y: 25.5, z: -41 }, at: { x: 8, y: 24.5, z: -30 }, name: "slope foundation and steps" },
  { eye: { x: 150, y: 85, z: 115 }, at: { x: 70, y: 20, z: 10 }, name: "aerial" },
  // The three-storey house on plot 7 (floors at 19.5, 23.0 and 26.3 m):
  // the living room with its table and benches, the bedroom over it, down
  // the stair well, and the top bedroom up to its ceiling's line; each
  // room from its short wall by the hall, along it.
  { eye: { x: 72.6, y: 21.1, z: 54.05 }, at: { x: 68.5, y: 20.0, z: 52.3 }, name: "ground floor" },
  { eye: { x: 72.6, y: 24.5, z: 54.05 }, at: { x: 68.3, y: 23.3, z: 52.0 }, name: "upstairs" },
  { eye: { x: 79.6, y: 28.0, z: 52.3 }, at: { x: 77.9, y: 23.2, z: 50.2 }, name: "stairwell" },
  { eye: { x: 72.6, y: 27.9, z: 54.05 }, at: { x: 68.3, y: 27.2, z: 52.0 }, name: "top floor" },
  { eye: { x: -62, y: 1.7, z: -75.2 }, at: { x: -25, y: 1.2, z: -56 }, name: "road", ground: true },
  { eye: { x: -44.2, y: 1.7, z: -68 }, at: { x: -32.8, y: 0.5, z: -52.5 }, name: "cut slope", ground: true },
  { eye: { x: -42.9, y: 0.9, z: -73.6 }, at: { x: -34.7, y: 0.1, z: -67.6 }, name: "verge", ground: true },
  { eye: { x: -62, y: 1.7, z: -75.2 }, at: { x: -25, y: 1.2, z: -56 }, name: "road at dusk", ground: true, dusk: true },
] as const;

const view = defineSystem("View", { reads: [og.Terrain], writes: [og.Camera, og.DayNight] }, (_query, time, world) => {
  const camera = world.resource(og.Camera);
  if (!camera.ok) throw new Error(camera.reason);
  const v = VIEWS[Math.min(VIEWS.length - 1, Math.floor(time.tick / 120))];
  let eye: Vector3 = v.eye;
  let at: Vector3 = v.at;
  if ("ground" in v) {
    const terrain = world.get(world.find("land")!, og.Terrain);
    if (!terrain.ok) throw new Error(terrain.reason);
    const up = (p: Vector3) => {
      const g = og.terrain.sample(world, { data: terrain.value.data, origin: { x: 0, y: 0, z: 0 }, x: p.x, z: p.z });
      if (!g.ok) throw new Error(g.reason);
      return { x: p.x, y: g.value.height + p.y, z: p.z };
    };
    eye = up(v.eye);
    at = up(v.at);
  }
  const day = world.resource(og.DayNight);
  if (day.ok) {
    day.value.enabled = "dusk" in v;
    day.value.start = 19.3;
    day.value.speed = 0;
  }
  camera.value.position = eye;
  camera.value.quaternion = og.transform.lookAt(eye, at);
  og.assert.reachable(v.name);
});

export default og.game({
  scenes: { main: "base/buildings/village" },
  systems: [view],
  start(world) {
    const land = og.terrain.load(world, "base/terrain/land");
    if (!land.ok) throw new Error(land.reason);
    const ground = world.spawn({ name: "land" });
    if (!ground.ok) throw new Error(ground.reason);
    const terrain = world.insert(ground.value, og.Terrain, { data: land.value.data });
    if (!terrain.ok) throw new Error(terrain.reason);
    const collider = world.insert(ground.value, og.Collider, { shape: "heightfield", mesh: land.value.geometry });
    if (!collider.ok) throw new Error(collider.reason);
    const roads = og.load.scene(world, "base/scatter/roads");
    if (!roads.ok) throw new Error(roads.reason);
    const placed = world.instantiate(roads.value);
    if (!placed.ok) throw new Error(placed.reason);
    const sky = world.resource(og.PhysicalSky);
    if (sky.ok) {
      sky.value.enabled = true;
      sky.value.haze = 3;
    }
  },
});
