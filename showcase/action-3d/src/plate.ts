// The alarm plate: a sensor flagstone (og.Collider sensor) in the west of the
// courtyard. Whatever stands on it, the knight, the revenant or a barrel,
// tolls the bell and the revenant hears it (og.ai.noise). Every tick its
// og.physics.sensorContents is checked against where they stand and against
// what og.SensorEntered and og.SensorExited added up to.
import { defineComponent, defineResource, defineSystem, f32, og, u32, type Entity, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { stoneMaps } from "./courtyard.ts";
import { must } from "./must.ts";

/** The plate's centre, half sizes and top; what it weighs, a bit each; the band either side of its edge a body's footprint may straddle. */
const PLATE = { x: -7, z: 0, half: 1, top: 0.08, margin: 0.6 } as const;
const WEIGHED = ["knight", "revenant-0", "barrel-0", "barrel-1", "barrel-2", "barrel-3"] as const;

/** Where a weighed body stood when the system last ran: the contents are that step's. */
const Footing = defineComponent("Footing", { x: f32(0), y: f32(0), z: f32(0) });

/** `inside` from sensorContents, `fromEvents` added up from the events (bits as WEIGHED), their count, the tolls. */
export const Plate = defineResource("Plate", { inside: u32(0), count: u32(0), fromEvents: u32(0), entered: u32(0), exited: u32(0), tolls: u32(0) });

export function startPlate(world: World): void {
  // It floats a centimetre over the flagstones, so the floor is never in it.
  const plate = must(world.spawn({ name: "alarm-plate", position: { x: PLATE.x, y: 0.01 + PLATE.top / 2, z: PLATE.z } }));
  must(world.insert(plate, og.Collider, { shape: "box", size: { x: PLATE.half * 2, y: PLATE.top, z: PLATE.half * 2 }, sensor: true }));
  must(world.insert(plate, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: PLATE.half * 2, height: PLATE.top, depth: PLATE.half * 2 })),
    material: must(og.render.standardMaterial(world, {
      ...stoneMaps(world, "flagstone", { x: 0.7, y: 0.7 }),
      color: { r: 0.86, g: 0.56, b: 0.27 },
      normalScale: { x: 1.4, y: 1.4 },
    })),
    receiveShadow: true,
  }));
}

const bitOf = (world: World, e: Entity): number => {
  const i = WEIGHED.findIndex((name) => world.find(name) === e);
  return i < 0 ? 0 : 1 << i;
};

export const AlarmPlate = defineSystem(
  "AlarmPlate",
  { reads: [og.Contact, og.SensorEntered, og.SensorExited, og.Transform], writes: [Plate, Footing], state: "session", value: "playing" },
  (_q, _time, world) => {
    const p = must(world.resource(Plate));
    const plate = world.find("alarm-plate")!;
    const sensors = [plate, world.find("gate-threshold")];
    const was = p.count;
    for (const e of world.events(og.SensorEntered)) {
      og.assert.always(sensors.includes(e.sensor), "only the plate and the gate's threshold are sensors");
      if (e.sensor !== plate) continue;
      const bit = bitOf(world, e.other);
      if (bit === 0) continue;
      og.assert.always((p.fromEvents & bit) === 0, "a body enters the plate once before it leaves");
      p.fromEvents |= bit;
      p.entered += 1;
    }
    for (const e of world.events(og.SensorExited)) {
      if (e.sensor !== plate) continue;
      const bit = bitOf(world, e.other);
      if (bit === 0) continue;
      og.assert.always((p.fromEvents & bit) !== 0, "a body leaves the plate only after entering");
      p.fromEvents &= ~bit;
      p.exited += 1;
    }
    const inside = must(og.physics.sensorContents(world, plate));
    let mask = 0;
    for (let i = 0; i < inside.length; i++) {
      og.assert.always(i === 0 || inside[i - 1]! < inside[i]!, "the plate's contents in entity order, each once", { inside });
      mask |= bitOf(world, inside[i]!);
    }
    // Where they stood at the last step: a body well over the plate is on it, one well off it is not (its footprint may straddle the edge).
    for (const [i, name] of WEIGHED.entries()) {
      const e = world.find(name);
      if (e === null) continue;
      const now = must(world.get(e, og.Transform)).position;
      const at = world.has(e, Footing) ? must(world.get(e, Footing)) : now;
      must(world.insert(e, Footing, { x: now.x, y: now.y, z: now.z }));
      const off = Math.max(Math.abs(at.x - PLATE.x), Math.abs(at.z - PLATE.z)) - PLATE.half;
      const on = (mask & (1 << i)) !== 0;
      if (off < -PLATE.margin && at.y < 0.5) og.assert.always(on, "the plate holds what stands well over it", { name, off });
      if (off > PLATE.margin) og.assert.always(!on, "the plate holds nothing well off it", { name, off });
    }
    og.assert.always(mask === p.fromEvents, "the plate's contents are what its events add up to", { mask, fromEvents: p.fromEvents });
    og.assert.sometimes(inside.length >= 2, "two on the alarm plate at once");
    p.inside = mask;
    p.count = inside.length;
    if (was === 0 && p.count > 0) {
      p.tolls += 1;
      sound(world, "hit-heavy", 0.5);
      must(og.ai.noise(world, { position: { x: PLATE.x, y: 0, z: PLATE.z }, loudness: 2, source: inside[0]! }));
      og.assert.reachable("the alarm plate tolls");
    }
  },
);

export function plateFacts(world: World) {
  const p = must(world.resource(Plate));
  return { plateInside: p.inside, plateCount: p.count, plateEntered: p.entered, plateExited: p.exited, plateTolls: p.tolls };
}
