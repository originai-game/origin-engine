// A sensor collider (og.Collider sensor: true) checked every tick against
// og.physics.sensorContents, entity ordering, body positions, and the sum of
// og.SensorEntered / og.SensorExited events across character, kinematic, and
// dynamic rigid bodies. src/sight.ts is the walker's fog of war, src/lever.ts
// its use key.
import { defineComponent, defineResource, defineSystem, f32, og, u32, type Entity, type World } from "@origingame/engine";
import { leverFacts, LeverLog, Presses, startLever, Use } from "./lever.ts";
import { sightFacts, startSight } from "./sight.ts";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const LAYER_WORLD = 1;
const LAYER_BODIES = 2;
const LAYER_PROPS = 8;

const PLATE = { x: -7, z: 0, half: 1, top: 0.08, margin: 0.6 } as const;
const WEIGHED = ["walker", "foe", "barrel"] as const;

const Footing = defineComponent("Footing", { x: f32(0), y: f32(0), z: f32(0) });
const Plate = defineResource("Plate", { inside: u32(0), count: u32(0), fromEvents: u32(0), entered: u32(0), exited: u32(0), tolls: u32(0) });

const bitOf = (world: World, e: Entity): number => {
  const i = WEIGHED.findIndex((name) => world.find(name) === e);
  return i < 0 ? 0 : 1 << i;
};

const AlarmPlate = defineSystem(
  "AlarmPlate",
  { reads: [og.Contact, og.SensorEntered, og.SensorExited, og.Transform], writes: [Plate, Footing] },
  (_q, _time, world) => {
    const p = must(world.resource(Plate));
    const plate = world.find("alarm-plate")!;
    const was = p.count;
    for (const e of world.events(og.SensorEntered)) {
      og.assert.always(e.sensor === plate, "only the alarm plate is a sensor");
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
      og.assert.reachable("the alarm plate tolls");
    }
  },
);

function start(world: World): void {
  const floor = must(world.spawn({ name: "floor", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(floor, og.Collider, { shape: "box", size: { x: 26, y: 0.5, z: 26 }, layers: LAYER_WORLD }));

  const plate = must(world.spawn({ name: "alarm-plate", position: { x: PLATE.x, y: 0.01 + PLATE.top / 2, z: PLATE.z } }));
  must(world.insert(plate, og.Collider, { shape: "box", size: { x: PLATE.half * 2, y: PLATE.top, z: PLATE.half * 2 }, sensor: true }));

  const walker = must(world.spawn({ name: "walker", position: { x: 0, y: 0, z: 3 } }));
  must(world.insert(walker, og.Collider, { shape: "capsule", radius: 0.34, height: 1.1, offset: { x: 0, y: 0.89, z: 0 }, layers: LAYER_BODIES }));
  must(world.insert(walker, og.CharacterController, { mass: 85, pushStrength: 600, stepHeight: 0.25, snapDistance: 0.3 }));

  const foe = must(world.spawn({ name: "foe", position: { x: 8, y: 0, z: 8 } }));
  must(world.insert(foe, og.RigidBody, { kind: "kinematic" }));
  must(world.insert(foe, og.Collider, { shape: "capsule", radius: 0.38, height: 1.15, offset: { x: 0, y: 0.92, z: 0 }, layers: LAYER_BODIES }));

  const barrel = must(world.spawn({ name: "barrel", position: { x: -10.4, y: 0, z: -9.8 } }));
  must(world.insert(barrel, og.RigidBody, { kind: "dynamic", mass: 18, linearDamping: 0.4, angularDamping: 0.6 }));
  must(world.insert(barrel, og.Collider, { shape: "cylinder", radius: 0.32, height: 0.9, offset: { x: 0, y: 0.45, z: 0 }, layers: LAYER_PROPS, mask: LAYER_WORLD | LAYER_BODIES | LAYER_PROPS, friction: 0.7 }));

  startSight(world, walker);
  startLever(world, walker);
}

export default og.game({
  tick: 60,
  seed: 1,
  resources: [Plate, LeverLog],
  systems: [Presses, ...og.systems.interact, Use, AlarmPlate],
  start,
  commands: {
    // The screen between the walker and what stands behind it, up or down.
    screen: (world, [up = "1"]) => { must(world.set(world.find("screen")!, og.SightBlocker, { enabled: up === "1" })); },
    // From this tick the game takes the jump presses its buffer still holds.
    ready: (world) => { must(world.resource(LeverLog)).ready = 1; },
  },
  facts(world: World) {
    const p = must(world.resource(Plate));
    return { plateInside: p.inside, plateCount: p.count, plateEntered: p.entered, plateExited: p.exited, plateTolls: p.tolls, ...sightFacts(world), ...leverFacts(world) };
  },
});
