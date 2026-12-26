// The harbour's coast and its lighthouse, whose two beams sweep the rain.
import { defineSystem, og, type World } from "@origingame/engine";
import { COAST, LIGHTHOUSE } from "../lib/coast.ts";
import { must } from "./must.ts";
import { SEA } from "./sea.ts";

/** Seconds for the lamp to turn once: two beams, so a flash every 6. */
export const TURN = 12;
const LAMP = { x: LIGHTHOUSE.x, y: LIGHTHOUSE.height + 21.7, z: LIGHTHOUSE.z };

export function startCoast(world: World): void {
  const terrain = must(og.terrain.load(world, "base/terrain/coast"));
  const ground = must(world.spawn({ name: "coast", position: { x: 0, y: 0, z: COAST.middle } }));
  must(world.insert(ground, og.Terrain, { data: terrain.data }));
  must(world.insert(ground, og.RigidBody, { kind: "fixed" }));
  must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: terrain.geometry, friction: 0.6 }));
  // The sea shoals and breaks over it.
  must(world.set(world.find(SEA)!, og.Sea, { seabed: ground }));

  must(world.instantiate(must(og.load.gltf(world, "base/models/lighthouse")), { name: "lighthouse", position: { x: LIGHTHOUSE.x, y: LIGHTHOUSE.height, z: LIGHTHOUSE.z } }));
  must(world.spawn({ name: "lamp", position: LAMP }));
  for (const [i, z] of [-1, 1].entries()) {
    const beam = must(world.spawn({ name: `lamp/beam-${i}`, parent: world.find("lamp")!, quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0, y: -0.02, z }) }));
    must(world.insert(beam, og.SpotLight, { color: { r: 1, g: 0.95, b: 0.82 }, intensity: 60, distance: 1800, angle: 0.045, penumbra: 0.7, radius: 0.4, mobility: "movable" }));
  }
  const bulb = must(world.spawn({ name: "lamp/bulb", parent: world.find("lamp")! }));
  must(world.insert(bulb, og.PointLight, { color: { r: 1, g: 0.9, b: 0.7 }, intensity: 0.15, distance: 30, radius: 0.4, mobility: "movable" }));
}

export const LampTurns = defineSystem("LampTurns", { writes: [og.Transform] }, (_q, time, world) => {
  must(world.set(world.find("lamp")!, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, ((time.elapsed % TURN) / TURN) * 2 * Math.PI) }));
});
