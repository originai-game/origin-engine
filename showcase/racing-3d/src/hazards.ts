// What a race puts beside and across the road. A plank barrier in the run-off
// past the first bend (content/props/barrier.ts, og.Destructible) splinters
// when a car leaves the road into it, and the hit plays in slow motion. A row
// of cones (light dynamic bodies) marks the hairpin. A farm gate on a hinge
// (og.Joint, revolute, its motor easing it shut) swings when a car runs wide. A ford
// is cut into the road (og.terrain.edit), filled (og.Water, og.Lake) and
// felt by the cars' hulls (og.Buoyancy); a sensor over it says who is in the
// water. A ray under the player's car (og.physics.castRay) reads the ground
// it is on: the gravel road or the grass beside it.
import { MATERIAL_WOOD, bool, defineComponent, defineResource, defineSystem, f64, og, u32, type Entity, type World } from "@origingame/engine";
import { Course, along } from "./course.ts";
import { groundAt } from "./hills.ts";
import { must, named } from "./must.ts";

/** Where along the line (metres) the hazards are. */
const CONES_AT = 118;
const FORD_AT = 176;
const GATE_AT = 150;
/** The terrain layer of the road (content/terrain/hills.ts). */
const GRAVEL = 2;
/** Seconds the barrier's break plays slowed (simulation time), and the scale. */
const CRASH_SECONDS = 0.8;
const CRASH_SCALE = 0.25;

/** What the hazards have seen: the barrier broken, cones knocked, the gate's swing, ticks in the ford, splashes, ticks off the road, whether the car is on it now. */
export const Hazards = defineResource("Hazards", {
  broken: u32(),
  knocked: u32(),
  gateAngle: f64(),
  wading: u32(),
  splashes: u32(),
  offRoad: u32(),
  onRoad: u32(),
  slowSince: f64(),
});

/** A cone; `hit` once a car has knocked it. */
export const Cone = defineComponent("Cone", { hit: bool(false) });

/**
 * Lay the hazards under `root` (the course), once. The loose bodies (the cones,
 * the gate's post and panel) stand at the top level, as the cars do: they roam free.
 */
export function layHazards(world: World, root: Entity, terrain: Entity): void {
  const box = must(og.render.boxGeometry(world, {}));

  // The barrier: across the run-off 55 m straight on from the grid, where a car that misses the first bend goes.
  const grid = along(world, must(world.resource(Course)).length - 9);
  const ahead = { x: -grid.left.z, z: grid.left.x };
  const bx = grid.position.x + ahead.x * 55;
  const bz = grid.position.z + ahead.z * 55;
  const barrierAt = { x: bx, y: groundAt(world, bx, bz), z: bz };
  const facing = og.transform.face(barrierAt, { x: bx + ahead.x, y: barrierAt.y, z: bz + ahead.z });
  // Standing, it is its og.Destructible's chunks from the first tick, which collide in place of a collider of its own.
  const barrier = must(world.instantiate(must(og.load.gltf(world, "base/props/barrier")), { name: "barrier", parent: root, position: barrierAt, quaternion: facing }));
  must(world.insert(barrier, og.Destructible, { ...must(og.destruction.material(world, MATERIAL_WOOD)), impactThreshold: 20 }));
  const road = must(og.path.nearest(world, must(world.resource(Course)).line, barrierAt)).distance;
  og.assert.always(road > 6, "the barrier stands clear of the road");

  // The cones: five on the inside of the hairpin.
  const orange = must(og.render.standardMaterial(world, { color: { r: 1, g: 0.35, b: 0.05 }, roughness: 0.6 }));
  const cone = must(og.render.coneGeometry(world, { radius: 0.25, height: 0.7, radialSegments: 12 }));
  for (let i = 0; i < 5; i++) {
    const at = along(world, CONES_AT + i * 2.5);
    const x = at.position.x + at.left.x * 3.2;
    const z = at.position.z + at.left.z * 3.2;
    const c = must(world.spawn({ name: `cone-${i}`, position: { x, y: groundAt(world, x, z) + 0.36, z } }));
    must(world.insert(c, og.Mesh, { geometry: cone, material: orange, castShadow: true }));
    must(world.insert(c, og.RigidBody, { kind: "dynamic", mass: 3 }));
    must(world.insert(c, og.Collider, { shape: "cylinder", radius: 0.22, height: 0.7, friction: 0.6 }));
    must(world.insert(c, Cone, {}));
  }

  // The gate: a post fixed beside the road and a 5 m panel hinged on it, swinging over the outside verge.
  const g = along(world, GATE_AT);
  const px = g.position.x - g.left.x * 8;
  const pz = g.position.z - g.left.z * 8;
  const py = groundAt(world, px, pz);
  const post = must(world.spawn({ name: "gate/post", position: { x: px, y: py + 0.8, z: pz }, scale: { x: 0.25, y: 1.6, z: 0.25 } }));
  must(world.insert(post, og.Mesh, { geometry: box, material: must(og.render.standardMaterial(world, { color: { r: 0.35, g: 0.25, b: 0.15 }, roughness: 0.9 })) }));
  must(world.insert(post, og.RigidBody, { kind: "fixed" }));
  must(world.insert(post, og.Collider, { shape: "box", size: { x: 0.25, y: 1.6, z: 0.25 } }));
  const panel = must(world.spawn({ name: "gate/panel", position: { x: px - g.left.x * 2.6, y: py + 0.9, z: pz - g.left.z * 2.6 }, quaternion: g.quaternion, scale: { x: 5, y: 1, z: 0.08 } }));
  must(world.insert(panel, og.Mesh, { geometry: box, material: must(og.render.standardMaterial(world, { color: { r: 0.78, g: 0.74, b: 0.66 }, roughness: 0.8 })), castShadow: true }));
  must(world.insert(panel, og.RigidBody, { kind: "dynamic", mass: 40, angularDamping: 1 }));
  must(world.insert(panel, og.Collider, { shape: "box", size: { x: 1, y: 1, z: 1 } }));
  const hinge = must(world.spawn({ name: "gate/hinge", parent: root }));
  must(world.insert(hinge, og.Joint, {
    kind: "revolute", body: post, other: panel, anchor: { x: 0, y: 0.1, z: 0 }, otherAnchor: { x: 2.6, y: 0, z: 0 }, axis: { x: 0, y: 1, z: 0 },
    limits: true, min: -1.7, max: 1.7, motor: "position", motorTarget: 0, motorStiffness: 30, motorDamping: 8,
  }));

  // The ford: the road dipped 0.9 m over a 7 m radius and filled to 0.5 m.
  const f = along(world, FORD_AT);
  const bed = groundAt(world, f.position.x, f.position.z);
  must(og.terrain.edit(world, must(world.get(terrain, og.Terrain)).data, { mode: "lower", center: { x: f.position.x, y: bed, z: f.position.z }, radius: 7, strength: 0.9, falloff: 0.6 }));
  const water = must(world.spawn({ name: "ford", parent: root, position: { x: f.position.x, y: bed - 0.4, z: f.position.z } }));
  must(world.insert(water, og.Water, {}));
  must(world.insert(water, og.Lake, { size: { x: 14, y: 14 } }));
  must(world.insert(water, og.RigidBody, { kind: "fixed" }));
  must(world.insert(water, og.Collider, { shape: "box", size: { x: 14, y: 2, z: 14 }, sensor: true }));
}

/** Give a racing car a hull the ford's water pushes and drags. */
export function float(world: World, car: Entity): void {
  must(world.insert(car, og.Buoyancy, { waterDensity: 1, drag: 3, angularDrag: 2 }));
}

export const Hazard = defineSystem(
  "Hazard",
  {
    // sensorContents reads the ford's contacts even without an event loop.
    reads: [og.Fractured, og.CollisionStarted, og.Splash, og.Contact],
    writes: [Hazards],
    access: { read: [og.Joint, og.Transform, og.Terrain, og.Vehicle], write: [Cone] },
    after: ["Laps"],
  },
  (_q, time, world) => {
    const h = must(world.resource(Hazards));
    const barrier = world.find("barrier");
    if (barrier === null) return;
    for (const f of world.events(og.Fractured)) {
      if (f.entity !== barrier || h.broken !== 0) continue;
      h.broken = 1;
      h.slowSince = time.elapsed;
      must(og.time.setScale(world, CRASH_SCALE));
      og.assert.reachable("a car breaks the barrier", { chunks: f.chunks });
    }
    if (h.slowSince > 0 && time.elapsed - h.slowSince >= CRASH_SECONDS) {
      h.slowSince = 0;
      must(og.time.setScale(world, 1));
    }
    for (const hit of world.events(og.CollisionStarted)) {
      for (const [e, other] of [[hit.a, hit.b], [hit.b, hit.a]] as const) {
        if (!world.has(e, Cone) || !world.has(other, og.Vehicle) || must(world.get(e, Cone)).hit) continue;
        must(world.set(e, Cone, { hit: true }));
        h.knocked += 1;
        og.assert.reachable("a car knocks a cone");
      }
    }
    for (const s of world.events(og.Splash)) {
      if (world.nameOf(s.entity) === "car") h.splashes += 1;
    }
    const ford = named(world, "ford");
    const inFord = must(og.physics.sensorContents(world, ford)).includes(named(world, "car"));
    if (inFord) {
      h.wading += 1;
      og.assert.reachable("the car fords the stream");
    }
    h.gateAngle = must(world.get(named(world, "gate/hinge"), og.Joint)).value;
    if (Math.abs(h.gateAngle) > 0.3) og.assert.reachable("a car swings the gate open");
    // The ground under the player's car: the road is gravel.
    const car = named(world, "car");
    const at = must(world.get(car, og.Transform)).position;
    const hit = must(og.physics.castRay(world, { origin: at, direction: { x: 0, y: -1, z: 0 }, maxDistance: 3, filter: { exclude: car } }));
    if (hit !== null && hit.body === named(world, "hills")) {
      const layer = must(og.terrain.sample(world, { data: must(world.get(hit.body, og.Terrain)).data, x: hit.point.x, z: hit.point.z })).layer;
      h.onRoad = layer === GRAVEL ? 1 : 0;
      if (layer !== GRAVEL) h.offRoad += 1;
    }
  },
);

export function hazardFacts(world: World) {
  const h = must(world.resource(Hazards));
  return { barrierBroken: h.broken, conesKnocked: h.knocked, gateAngle: Number(h.gateAngle.toFixed(2)), wading: h.wading, splashes: h.splashes, offRoad: h.offRoad, onRoad: h.onRoad };
}
