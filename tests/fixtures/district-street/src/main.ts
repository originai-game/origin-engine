import { og, defineSystem } from "@origingame/engine";
import type { World } from "@origingame/engine";

/** The cooked ground's height at (x, z): the district lies on its relief. */
function ground(world: World, x: number, z: number): number {
  const land = og.terrain.load(world, "base/terrain/land");
  if (!land.ok) throw new Error(land.reason);
  const s = og.terrain.sample(world, { data: land.value.data, origin: { x: 0, y: 0, z: 0 }, x, z });
  if (!s.ok) throw new Error(s.reason);
  return s.value.height;
}

const view = defineSystem("View", { writes: [og.Camera] }, (_query, time, world) => {
  const camera = world.resource(og.Camera);
  if (!camera.ok) throw new Error(camera.reason);
  let floor: number;
  if (time.tick < 180) {
    const x = 75 + time.tick * 0.05;
    floor = ground(world, x, 80);
    camera.value.position = { x, y: floor + 1.7, z: 80 };
    camera.value.quaternion = og.transform.lookAt(camera.value.position, { x: x + 35, y: ground(world, x + 35, 72) + 4, z: 72 });
    og.assert.reachable("street view");
  } else if (time.tick >= 300) {
    // The empty lot between two houses at x 68 to 82, z 16 to 26, whose
    // yard falls 1.5 m from the pavement: the edging down the pavement's
    // back at the lot line, seen from the yard.
    floor = ground(world, 79, 23.5);
    camera.value.position = { x: 79, y: floor + 1.7, z: 23.5 };
    camera.value.quaternion = og.transform.lookAt(camera.value.position, { x: 68, y: ground(world, 68, 19) + 0.2, z: 19 });
    og.assert.reachable("yard gap view");
  } else {
    floor = ground(world, 90, -25);
    camera.value.position = { x: 90, y: floor + 55, z: -25 };
    camera.value.quaternion = og.transform.lookAt(camera.value.position, { x: 90, y: ground(world, 90, 40), z: 40 });
    og.assert.reachable("block view");
  }
  og.assert.always(camera.value.position.y > floor + 1.6, "camera stays above the road");
});

export default og.game({
  scenes: { main: "base/districts/town" },
  systems: [view],
  start(world) {
    og.stream.setBudget(world, 512 * 1024 * 1024);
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
      sky.value.haze = 4;
    }
  },
});
