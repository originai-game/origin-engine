// The harbour's coast and its lighthouse, whose two beams sweep the rain.
import { defineSystem, og, type World } from "@origingame/engine";
import { LAMP_HEIGHT } from "../lib/beacon.ts";
import { COAST, LIGHTHOUSE, MOUTH, coastHeight } from "../lib/coast.ts";
import { must } from "./must.ts";
import { SEA } from "./sea.ts";

/** Seconds for the lamp to turn once: two beams, so a flash every 6. */
export const TURN = 12;
const LAMP = { x: LIGHTHOUSE.x, y: LIGHTHOUSE.height + 21.7, z: LIGHTHOUSE.z };

/** x, z and heading of each cottage. */
const VILLAGE: readonly (readonly [number, number, number])[] = [
  [-52, -334, 0.1], [-38, -336, -0.05], [-22, -334, 0.06], [-7, -337, 0], [9, -334, -0.08], [24, -336, 0.04], [40, -334, -0.1], [54, -331, -0.2],
  [-94, -300, 1.4], [-95, -282, 1.55], [-93, -262, 1.6], [95, -296, -1.45], [94, -276, -1.6], [96, -254, -1.55],
];

export function startCoast(world: World): void {
  const terrain = must(og.terrain.load(world, "base/terrain/coast"));
  const ground = must(world.spawn({ name: "coast", position: { x: 0, y: 0, z: COAST.middle } }));
  must(world.insert(ground, og.Terrain, { data: terrain.data }));
  must(world.insert(ground, og.RigidBody, { kind: "fixed" }));
  must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: terrain.geometry, friction: 0.6 }));
  // The sea shoals and breaks over it.
  must(world.set(world.find(SEA)!, og.Sea, { seabed: ground }));

  must(world.instantiate(must(og.load.gltf(world, "base/models/lighthouse")), { name: "lighthouse", position: { x: LIGHTHOUSE.x, y: LIGHTHOUSE.height, z: LIGHTHOUSE.z } }));
  // Red to port and green to starboard for a boat coming in.
  for (const [colour, side, light] of [["red", -1, { r: 1, g: 0.06, b: 0.04 }], ["green", 1, { r: 0.05, g: 1, b: 0.3 }]] as const) {
    const at = { x: MOUTH.x + side * (MOUTH.half + 3), z: MOUTH.z - 2 };
    const y = coastHeight(at.x, at.z);
    must(world.instantiate(must(og.load.gltf(world, `base/models/beacon-${colour}`)), { name: `beacon-${colour}`, position: { ...at, y } }));
    const lit = must(world.spawn({ name: `beacon-${colour}/light`, position: { ...at, y: y + LAMP_HEIGHT + 0.5 } }));
    must(world.insert(lit, og.PointLight, { color: light, intensity: 0.12, distance: 60, radius: 0.2, mobility: "movable" }));
  }
  // The village round the head of the bay, its windows to the water.
  for (let i = 0; i < VILLAGE.length; i++) {
    const [x, z, heading] = VILLAGE[i]!;
    must(world.instantiate(must(og.load.gltf(world, "base/models/cottage")), { name: `cottage-${i}`, position: { x, y: coastHeight(x, z), z }, quaternion: og.transform.fromHeading(heading) }));
  }
  must(world.spawn({ name: "lamp", position: LAMP }));
  for (const [i, z] of [-1, 1].entries()) {
    const beam = must(world.spawn({ name: `lamp/beam-${i}`, parent: world.find("lamp")!, quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0, y: -0.02, z }) }));
    must(world.insert(beam, og.SpotLight, { color: { r: 1, g: 0.95, b: 0.82 }, intensity: 500, distance: 1800, angle: 0.045, penumbra: 0.7, radius: 0.4, mobility: "movable" }));
  }
  const bulb = must(world.spawn({ name: "lamp/bulb", parent: world.find("lamp")! }));
  must(world.insert(bulb, og.PointLight, { color: { r: 1, g: 0.9, b: 0.7 }, intensity: 0.15, distance: 30, radius: 0.4, mobility: "movable" }));
}

export const LampTurns = defineSystem("LampTurns", { writes: [og.Transform] }, (_q, time, world) => {
  must(world.set(world.find("lamp")!, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, ((time.elapsed % TURN) / TURN) * 2 * Math.PI) }));
});
