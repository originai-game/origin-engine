import { og, defineSystem } from "@origingame/engine";

// Three views of the village: at eye level up the slope, from above, and
// inside a ground floor.
const VIEWS = [
  { eye: { x: 93, y: 23.4, z: 30 }, at: { x: 84, y: 24, z: -8 }, name: "eye level" },
  { eye: { x: 150, y: 85, z: 115 }, at: { x: 70, y: 20, z: 10 }, name: "aerial" },
  { eye: { x: 75.5, y: 22.7, z: 25.5 }, at: { x: 83.6, y: 22.4, z: 21.1 }, name: "interior" },
] as const;

const view = defineSystem("View", { writes: [og.Camera] }, (_query, time, world) => {
  const camera = world.resource(og.Camera);
  if (!camera.ok) throw new Error(camera.reason);
  const v = VIEWS[Math.min(VIEWS.length - 1, Math.floor(time.tick / 120))];
  camera.value.position = v.eye;
  camera.value.quaternion = og.transform.lookAt(v.eye, v.at);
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
    const sky = world.resource(og.PhysicalSky);
    if (sky.ok) {
      sky.value.enabled = true;
      sky.value.haze = 3;
    }
  },
});
