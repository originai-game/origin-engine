// The garage, a second scene: asked for from the title, it is preloaded
// behind a loading stage (og.scene.preload, og.scene.progress, og.loading)
// and put in place (og.scene.change); the car is parked on its turntable
// under a solo shot, and a pick retunes and repaints it for free driving.
// Leaving puts the circuit back and lets the garage's preload go
// (og.scene.release).
import { defineEvent, defineResource, defineSystem, og, str, u32, type Entity, type World } from "@origingame/engine";
import { Held } from "./car.ts";
import { START, TURNTABLE } from "../lib/circuit.ts";
import { groundAt } from "./hills.ts";
import { must, named } from "./must.ts";
import { carIds, carModelAsset, tune } from "./tuning.ts";

const GARAGE = "garage";
const CIRCUIT = "circuit";

export function prepareGarage(world: World) {
  must(og.scene.preload(world, GARAGE));
}

function fillBays(world: World, selected: string) {
  const parked = carIds(world).filter((id) => id !== selected);
  for (const [index, bay] of ["garage/east", "garage/west"].entries()) {
    const asset = must(og.load.gltf(world, carModelAsset(parked[index]!)));
    must(world.set(named(world, bay), og.Model, { asset }));
  }
}

function serviceBay(world: World, parent: Entity, floor: number) {
  const bay = must(world.spawn({ name: "garage/bay", parent, position: { ...TURNTABLE, y: floor } }));
  const geometry = must(og.render.boxGeometry(world, {}));
  const floorMat = must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/garage-floor-diff")),
    mapRepeat: { x: 6, y: 5 },
    color: { r: 0.85, g: 0.88, b: 0.92 },
    metalness: 0.14,
    roughness: 0.42,
  }));
  const steel = must(og.render.standardMaterial(world, { color: { r: 0.08, g: 0.11, b: 0.16 }, metalness: 0.5, roughness: 0.38 }));
  const panel = must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/concrete-diff")),
    mapRepeat: { x: 5, y: 2.2 },
    color: { r: 0.36, g: 0.42, b: 0.48 },
    roughness: 0.62,
  }));
  const stripe = must(og.render.standardMaterial(world, { color: { r: 1, g: 0.36, b: 0.015 }, roughness: 0.46 }));
  const neon = must(og.render.standardMaterial(world, { emissive: { r: 3, g: 3.5, b: 4 } }));
  function slab(material: typeof steel, x: number, y: number, z: number, w: number, h: number, d: number) {
    const part = must(world.spawn({ parent: bay, position: { x, y, z }, scale: { x: w, y: h, z: d } }));
    must(world.insert(part, og.Mesh, { geometry, material, receiveShadow: true, castShadow: true }));
  }
  slab(floorMat, 0, -0.16, 0, 18, 0.22, 16);
  slab(steel, 0, 7, 0, 18, 0.2, 16);
  for (const side of [-1, 1]) {
    slab(panel, 9 * side, 3.4, 0, 0.2, 7, 16);
    slab(panel, 0, 3.4, 8 * side, 18, 7, 0.2);
    slab(stripe, 8.87 * side, 1.6, 0, 0.1, 0.21, 16);
    if (side > 0) slab(stripe, 0, 1.6, 7.87, 18, 0.21, 0.1);
    slab(neon, side * 2.8, 6.75, 0, 0.48, 0.12, 12);
    slab(stripe, side * 3.6, -0.04, 0, 0.095, 0.015, 16);
  }
  for (let i = -3; i <= 3; i++) {
    slab(steel, i * 2.5, 3.4, -7.7, 0.24, 7, 0.36);
    slab(steel, 8.7, 3.4, i * 2.5, 0.36, 7, 0.24);
    slab(neon, i * 2.5, 3.2, -7.48, 0.085, 3.2, 0.06);
    slab(neon, 8.48, 3.2, i * 2.5, 0.06, 3.2, 0.085);
  }
  // Motorsport workshop equipment in front of turntable.glb's diagonal backdrop wall.
  const cabinet = must(og.load.gltf(world, "base/models/tool-cabinet"));
  const rack = must(og.load.gltf(world, "base/models/tire-rack"));
  const facingBay = og.transform.fromHeading(-0.9109);
  must(world.instantiate(rack, { name: "garage/tire-rack-0", parent: bay, position: { x: 2.23, y: -0.05, z: -4.14 }, quaternion: facingBay }));
  must(world.instantiate(rack, { name: "garage/tire-rack-1", parent: bay, position: { x: 3.64, y: -0.05, z: -2.32 }, quaternion: facingBay }));
  must(world.instantiate(cabinet, { name: "garage/tool-cabinet-0", parent: bay, position: { x: 4.81, y: -0.05, z: -0.82 }, quaternion: facingBay }));
}

/** Where the garage is: 0 away, 1 loading, 2 asked to be put in place, 3 in place, 4 on the way back; the car picked. */
export const Garage = defineResource("Garage", { phase: u32(), car: str(16, "roadster"), visits: u32() });

/** `enter` the garage, `pick` a car in it, `leave` it. */
export const GarageRequest = defineEvent("GarageRequest", { action: str(8), car: str(16) });

export const garageCommands = {
  /** `garage[:<pick>:<car>|:leave]`: go to the garage, pick a car in it, or leave it. */
  garage: (world: World, [action = "enter", car = ""]: readonly string[]) => {
    og.input.intent(world, GarageRequest, { action, car });
  },
};

export const GarageKeeper = defineSystem(
  "GarageKeeper",
  {
    queries: { vegetation: { all: [og.GroundCover] } },
    reads: [GarageRequest, og.SceneChanged],
    writes: [Garage, og.CameraBrain],
    access: { write: [og.GroundCover, og.Terrain, og.Transform, og.Parent, og.Velocity, og.Vehicle, og.RigidBody, og.Collider, og.Mesh, og.Model, og.VirtualCamera, og.FollowCamera, Held] },
  },
  (q, _t, world) => {
    function outdoors(visible: boolean) {
      for (const id of ["hills", "range"]) must(world.set(named(world, id), og.Terrain, { visible }));
      for (const a of q.archetypes()) {
        for (let i = 0; i < a.count; i++) must(world.set(a.entity(i), og.GroundCover, { visible }));
      }
    }
    const g = must(world.resource(Garage));
    const car = named(world, "car");
    for (const req of world.events(GarageRequest)) {
      if (req.action === "enter" && g.phase === 0) {
        g.phase = 1;
        prepareGarage(world);
      } else if (req.action === "pick" && g.phase === 3) {
        g.car = req.car;
        const body = named(world, "car/body");
        const deck = must(world.get(car, og.Transform)).position.y + must(world.get(body, og.Transform)).position.y;
        tune(world, car, body, req.car);
        park(world, car, TURNTABLE.x, TURNTABLE.z, deck - must(world.get(body, og.Transform)).position.y);
        fillBays(world, g.car);
        og.assert.reachable("a car is picked in the garage", { car: req.car });
      } else if (req.action === "leave" && g.phase === 3) {
        g.phase = 4;
        must(og.scene.change(world, CIRCUIT));
      }
    }
    if (g.phase === 1) {
      const p = must(og.scene.progress(world, GARAGE));
      must(og.loading.stage(world, { id: "garage", fraction: p.fraction, label: "Garage" }));
      if (p.ready) {
        must(og.loading.done(world));
        must(og.scene.change(world, GARAGE));
        g.phase = 2;
      }
    }
    for (const changed of world.events(og.SceneChanged)) {
      const name = og.scene.current(world) ?? "";
      if (g.phase === 2 && name.endsWith(GARAGE)) {
        g.phase = 3;
        g.visits += 1;
        const ground = groundAt(world, TURNTABLE.x, TURNTABLE.z) + 1;
        outdoors(false);
        serviceBay(world, changed.root, ground);
        must(world.set(named(world, "garage/turntable"), og.Transform, { position: { ...TURNTABLE, y: ground - 0.24 } }));
        for (const [name, x, z, heading] of [["garage/east", 6, 1.1, -1.2], ["garage/west", 0.3, -5.4, -0.25]] as const) {
          must(world.set(named(world, name), og.Transform, { position: { x: TURNTABLE.x + x, y: ground - 0.05, z: TURNTABLE.z + z }, quaternion: og.transform.fromHeading(heading) }));
        }
        fillBays(world, g.car);
        // The deck is 0.28 m above the plinth pivot. The display car rests
        // on it, not on the terrain sampled by the driving suspension.
        const body = must(world.get(named(world, "car/body"), og.Transform));
        must(world.set(car, og.RigidBody, { kind: "fixed" }));
        park(world, car, TURNTABLE.x, TURNTABLE.z, ground - 0.24 + 0.28 - body.position.y);
        const shot = must(world.spawn({ name: "cam/garage", parent: changed.root, position: { x: TURNTABLE.x - 5.4, y: ground + 1.85, z: TURNTABLE.z + 4.2 } }));
        must(world.insert(shot, og.VirtualCamera, { lookAt: car, lookOffset: { x: 0.25, y: 0.55, z: 0.25 }, fov: 34, blendTime: 0 }));
        must(world.resource(og.CameraBrain)).solo = shot;
        og.assert.reachable("the garage is put in place");
      } else if (g.phase === 4 && name.endsWith(CIRCUIT)) {
        g.phase = 0;
        outdoors(true);
        must(og.scene.release(world, GARAGE));
        must(world.resource(og.CameraBrain)).solo = 0 as Entity;
        must(world.set(car, og.RigidBody, { kind: "dynamic" }));
        park(world, car, START.x, START.z, groundAt(world, START.x, START.z) + 1);
        must(world.set(car, og.FollowCamera, { primed: false }));
        must(world.remove(car, Held));
        og.assert.reachable("the circuit comes back from the garage");
      }
    }
  },
);

/** Stand the car still at (x, z), facing +Z, held. */
function park(world: World, car: Entity, x: number, z: number, y: number): void {
  must(world.set(car, og.Transform, { position: { x, y, z }, quaternion: { x: 0, y: 0, z: 0, w: 1 } }));
  must(world.set(car, og.Velocity, { linear: { x: 0, y: 0, z: 0 }, angular: { x: 0, y: 0, z: 0 } }));
  if (!world.has(car, Held)) must(world.insert(car, Held, {}));
}

export function garageFacts(world: World) {
  const g = must(world.resource(Garage));
  return { garage: g.phase, garageCar: g.car, visits: g.visits };
}
