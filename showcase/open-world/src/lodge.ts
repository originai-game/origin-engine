import { bool, defineResource, f32, defineSystem, Entity, math, NAV_ARRIVED, Navigation, og, u32, type Vector3, type World } from "@origingame/engine";
import { groundAt, type Settlement } from "./island.ts";
import { traveller } from "./traveller.ts";
import { Skies } from "./weather.ts";
import { LAMP_INTENSITY, LAMP_LUMINANCE } from "../lib/lamp.ts";

/** The warden's study door is stiff: use must be held on it this many ticks. */
const DOOR_HOLD = 30;
/** Where the explorer stands in the yard: this far out from the lodge's front door. */
const STAND = 2.2;
/** Metres from its yard point within which the warden is out in the yard. */
const YARD_REACHED = 0.6;
/** Where the explorer stands in the hall to use the study door: this far from it. */
const HALL = 1.5;

/**
 * The warden's lodge, the village's house nearest level with the ground before its door: the warden's study door
 * (held to force, its navmesh link opening with it, the warden walking out through it into the hall), and in the yard
 * a lever that lights the lodge's lamp, a second lever behind a pillar out of sight, and a crate to pick up and throw
 * onto the pressure plate that opens the yard gate.
 */
export const Lodge = defineResource("Lodge", {
  nav: Navigation(),
  door: Entity(),
  frontDoor: Entity(),
  lever: Entity(),
  hidden: Entity(),
  crate: Entity(),
  plate: Entity(),
  gate: Entity(),
  warden: Entity(),
  body: Entity(),
  lamp: Entity(),
  lampGlow: Entity(),
  leverArm: Entity(),
  hallLight: Entity(),
  interacted: u32(0),
  linkReached: u32(0),
  gateSwung: bool(false),
  /** The study door on the ground plan and the way from it into the hall. */
  doorX: f32(0),
  doorZ: f32(0),
  hallX: f32(0),
  hallZ: f32(0),
  /** The yard before the front door on the lodge's navmesh (found: it has floor there), and whether the warden is sent out to it. */
  yardFound: bool(false),
  yardX: f32(0),
  yardY: f32(0),
  yardZ: f32(0),
  wardenSentOut: bool(false),
  /** The front door's foot, the way out of it, and the upper floor's height (the front door's floor's if none). */
  frontX: f32(0),
  frontY: f32(0),
  frontZ: f32(0),
  outX: f32(0),
  outZ: f32(1),
  upperY: f32(0),
  /** The explorer's stands: in the hall before the study door, and in the yard before the front door. */
  hallStandX: f32(0),
  hallStandY: f32(0),
  hallStandZ: f32(0),
  yardStandX: f32(0),
  yardStandY: f32(0),
  yardStandZ: f32(0),
});

/** The lodge's front door: of each house's door nearest the middle of its plot's front edge, the one standing lowest over the ground before it. */
function frontDoor(world: World, { plots }: Settlement): { door: Entity; at: Vector3; out: Vector3 } | null {
  const doors = og.play.entitiesWith(world, "og.Door");
  let lodge: { door: Entity; at: Vector3; out: Vector3; drop: number } | null = null;
  for (const [n, plot] of plots.entries()) {
    const house = world.find(`plot-${n}`);
    const middle = house === null ? null : world.get(house, og.Transform);
    if (house === null || !middle?.ok) continue;
    const [a, b, c, d] = plot.corners;
    const front = { x: (a!.x + b!.x) / 2, z: (a!.y + b!.y) / 2 };
    // Out of the house: from the plot's middle to its front edge, the road's side.
    const mx = (a!.x + b!.x + c!.x + d!.x) / 4;
    const mz = (a!.y + b!.y + c!.y + d!.y) / 4;
    let best: { door: Entity; at: Vector3; d: number } | null = null;
    for (const door of doors.ok ? doors.value : []) {
      const parent = world.get(door, og.Parent);
      const m = og.transform.matrixWorld(world, door);
      if (!parent.ok || parent.value.entity !== house || !m.ok) continue;
      const at = og.transform.decompose(m.value).position;
      const d = Math.hypot(at.x - front.x, at.z - front.z);
      if (best === null || d < best.d) best = { door, at, d };
    }
    if (best === null) continue;
    const dx = front.x - mx;
    const dz = front.z - mz;
    const len = Math.hypot(dx, dz) || 1;
    const out = { x: dx / len, y: 0, z: dz / len };
    const drop = best.at.y - groundAt(world, best.at.x + out.x * STAND, best.at.z + out.z * STAND);
    if (lodge === null || drop < lodge.drop) lodge = { door: best.door, at: best.at, out, drop };
  }
  return lodge;
}

/** Of the lodge's ground-floor doors but its front door, one with the hall's floor clear `HALL` metres before it and a room behind it: the door, the hall's way from it, the explorer's stand and the warden's place behind it. */
function studyDoor(world: World, nav: Navigation, house: Entity, floor: number, front: Entity): { door: Entity; at: Vector3; hall: Vector3; stand: Vector3; behind: Vector3 } | null {
  const doors = og.play.entitiesWith(world, "og.Door");
  for (const door of doors.ok ? doors.value : []) {
    if (door === front) continue;
    const parent = world.get(door, og.Parent);
    const m = og.transform.matrixWorld(world, door);
    if (!parent.ok || parent.value.entity !== house || !m.ok) continue;
    const pose = og.transform.decompose(m.value);
    const at = pose.position;
    if (Math.abs(at.y - floor) > 0.3) continue;
    const fwd = og.transform.forward(pose.quaternion);
    for (const side of [1, -1]) {
      const hall = { x: fwd.x * side, y: 0, z: fwd.z * side };
      const probe = (o: number) => og.nav.nearest(world, nav, { x: at.x + hall.x * o, y: at.y, z: at.z + hall.z * o }, { x: 0.3, y: 0.6, z: 0.3 });
      const stand = probe(HALL);
      const near = probe(0.9);
      const behind = probe(-0.9);
      if (stand !== null && near !== null && behind !== null) return { door, at, hall, stand, behind };
    }
  }
  return null;
}

/** A point on the ground at (x, z), `up` metres above it. */
function onGround(world: World, x: number, z: number, up = 0): Vector3 {
  return { x, y: groundAt(world, x, z) + up, z };
}

function mesh(world: World, e: Entity, geometry: ReturnType<typeof og.render.boxGeometry>, material: ReturnType<typeof og.render.standardMaterial>): void {
  if (geometry.ok && material.ok) world.insert(e, og.Mesh, { geometry: geometry.value, material: material.value, castShadow: true, receiveShadow: true });
}

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export function startLodge(world: World, settlement: Settlement): void {
  const lodge = world.resource(Lodge);
  const front = frontDoor(world, settlement);
  if (!lodge.ok || front === null) return;
  const l = lodge.value;
  // The village's doors link the lodge's navmesh: each og.Door's link is on it.
  const nav = must(og.nav.load(world, "base/nav/lodge"));
  l.nav = nav.mesh;
  const doors = og.play.entitiesWith(world, "og.Door");
  for (const door of doors.ok ? doors.value : []) world.set(door, og.Door, { mesh: nav.mesh });
  const house = world.get(front.door, og.Parent);
  const study = house.ok ? studyDoor(world, nav.mesh, house.value.entity, front.at.y, front.door) : null;
  if (study === null) throw new Error("the lodge has no study door with the hall's floor before it");
  l.door = study.door;
  world.set(study.door, og.Interactable, { holdTicks: DOOR_HOLD });
  const position = { x: front.at.x - front.out.x * 1.6, y: front.at.y + 2.2, z: front.at.z - front.out.z * 1.6 };
  l.hallLight = must(world.spawn({ name: "lodge/hall-light", position, quaternion: og.transform.lookAt(position, study.at) }));
  must(world.insert(l.hallLight, og.RectLight, {
    width: 3, height: 1.8, color: { r: 1, g: 0.82, b: 0.65 }, intensity: 1, castShadow: true,
  }));

  // The explorer's stand in the yard before the front door, and the yard's things about it: right, behind and left of it seen from there.
  const out = front.out;
  const right = { x: -out.z, z: out.x };
  const stand = { x: front.at.x + out.x * STAND, z: front.at.z + out.z * STAND };
  const at = (r: number, o: number, up = 0) => onGround(world, stand.x + right.x * r + out.x * o, stand.z + right.z * r + out.z * o, up);
  const facing = og.transform.fromHeading(Math.atan2(right.x, right.z));
  // Where the warden comes out to through the front door: the yard a metre out from it, on the lodge's navmesh.
  const yard = og.nav.nearest(world, nav.mesh, { x: front.at.x + out.x, y: front.at.y, z: front.at.z + out.z }, { x: 0.4, y: 0.8, z: 0.4 });
  og.assert.always(yard !== null, "the lodge's navmesh has floor in the yard before its front door");
  if (yard !== null) Object.assign(l, { yardFound: true, yardX: yard.x, yardY: yard.y, yardZ: yard.z });

  const post = og.render.boxGeometry(world, { width: 0.1, height: 0.95, depth: 0.1 });
  const plinthGeo = og.render.boxGeometry(world, { width: 0.38, height: 0.26, depth: 0.38 });
  const collarGeo = og.render.boxGeometry(world, { width: 0.2, height: 0.08, depth: 0.2 });
  const knobGeo = og.render.sphereGeometry(world, { radius: 0.085 });
  const iron = og.render.standardMaterial(world, { color: { r: 0.09, g: 0.1, b: 0.105 }, metalness: 0.65, roughness: 0.48 });
  const bronze = og.render.standardMaterial(world, { color: { r: 0.48, g: 0.36, b: 0.2 }, metalness: 0.7, roughness: 0.4 });
  const timber = og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/planks-diff")),
    normalMap: must(og.load.texture(world, "base/textures/planks-nor")),
    color: { r: 0.56, g: 0.42, b: 0.28 }, roughness: 0.78,
  });
  const stone = og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/village-stone-diff")),
    normalMap: must(og.load.texture(world, "base/textures/village-stone-nor")),
    color: { r: 0.78, g: 0.74, b: 0.68 }, roughness: 0.88,
  });
  const lever = must(world.spawn({ name: "lodge/lever", position: at(2.4, 0, 0.55), quaternion: facing }));
  world.insert(lever, og.Interactable, {});
  world.insert(lever, og.Toggle, {});
  mesh(world, must(world.spawn({ parent: lever, position: { x: 0, y: -0.42, z: 0 } })), plinthGeo, stone);
  mesh(world, must(world.spawn({ parent: lever, position: { x: 0, y: -0.26, z: 0 } })), collarGeo, iron);
  const leverArm = must(world.spawn({ name: "lodge/lever/arm", parent: lever, position: { x: 0, y: -0.22, z: 0 }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, -0.28) }));
  mesh(world, must(world.spawn({ parent: leverArm, position: { x: 0, y: 0.42, z: 0 } })), post, iron);
  mesh(world, must(world.spawn({ parent: leverArm, position: { x: 0, y: 0.9, z: 0 } })), knobGeo, bronze);
  // A lever behind a pillar: in reach and in the cone when the explorer turns to the road, out of sight.
  const hidden = must(world.spawn({ name: "lodge/hidden-lever", position: at(0, 2.5, 0.55), quaternion: facing }));
  world.insert(hidden, og.Interactable, {});
  world.insert(hidden, og.Toggle, {});
  mesh(world, hidden, post, iron);
  mesh(world, must(world.spawn({ parent: hidden, position: { x: 0, y: -0.42, z: 0 } })), plinthGeo, stone);
  mesh(world, must(world.spawn({ parent: hidden, position: { x: 0, y: -0.26, z: 0 } })), collarGeo, iron);
  mesh(world, must(world.spawn({ parent: hidden, position: { x: 0, y: 0.52, z: 0 } })), knobGeo, iron);
  const pillar = must(world.spawn({ name: "lodge/pillar", position: at(0, 1.3, 1), quaternion: facing }));
  world.insert(pillar, og.Collider, { shape: "box", size: { x: 1, y: 2, z: 0.4 }, layers: 1 });
  mesh(world, pillar, og.render.boxGeometry(world, { width: 1, height: 2, depth: 0.4 }), stone);
  mesh(world, must(world.spawn({ parent: pillar, position: { x: 0, y: -0.86, z: 0 } })), og.render.boxGeometry(world, { width: 1.18, height: 0.28, depth: 0.58 }), stone);
  const cap = must(world.spawn({ parent: pillar, position: { x: 0, y: 0.94, z: 0 } }));
  mesh(world, cap, og.render.boxGeometry(world, { width: 1.12, height: 0.14, depth: 0.52 }), stone);

  // Decorative perimeter stone wall (no colliders) framing the yard along o = +1.3 and linking to the gateposts.
  const placeWall = (r: number, o: number, width: number, depth: number, height = 0.92) => {
    const wall = must(world.spawn({ position: at(r, o, height * 0.5 - 0.08), quaternion: facing }));
    mesh(world, wall, og.render.boxGeometry(world, { width, height, depth }), stone);
    const coping = must(world.spawn({ parent: wall, position: { x: 0, y: height * 0.5 + 0.04, z: 0 } }));
    mesh(world, coping, og.render.boxGeometry(world, { width: width + 0.08, height: 0.1, depth: depth + 0.06 }), stone);
  };
  placeWall(1.95, 1.3, 0.34, 3.4);
  const cornerPier = must(world.spawn({ position: at(3.75, 1.3, 0.58), quaternion: facing }));
  mesh(world, cornerPier, og.render.boxGeometry(world, { width: 0.52, height: 1.25, depth: 0.52 }), stone);
  mesh(world, must(world.spawn({ parent: cornerPier, position: { x: 0, y: 0.66, z: 0 } })), og.render.boxGeometry(world, { width: 0.6, height: 0.12, depth: 0.6 }), stone);
  placeWall(-4.21, 1.3, 0.34, 2.82);
  placeWall(-5.62, 0.72, 1.15, 0.34);
  placeWall(-8.38, 0, 0.34, 1.25);

  // The crate, thrown onto the plate two metres past it; only the crate's layer (8) weighs on the plate.
  const crateModel = og.load.gltf(world, "base/models/cargo-crate");
  const barrelModel = og.load.gltf(world, "base/models/oak-barrel");
  const crate = must(world.spawn({ name: "lodge/crate", position: at(-2, 0, 0.3), quaternion: facing }));
  world.insert(crate, og.RigidBody, { kind: "dynamic", linearDamping: 2 });
  world.insert(crate, og.Collider, { shape: "box", size: { x: 0.5, y: 0.5, z: 0.5 }, layers: 9 });
  world.insert(crate, og.Interactable, {});
  world.insert(crate, og.Grab, { carry: { x: 0, y: 1, z: 0.8 }, throwSpeed: 8 });
  if (crateModel.ok) {
    world.instantiate(crateModel.value, { name: "lodge/crate/model", parent: crate });
  } else {
    mesh(world, crate, og.render.boxGeometry(world, { width: 0.5, height: 0.5, depth: 0.5 }), timber);
  }
  const plate = must(world.spawn({ name: "lodge/plate", position: at(-4.2, 0, 0.05), quaternion: facing }));
  world.insert(plate, og.Collider, { shape: "box", size: { x: 2, y: 0.6, z: 3 }, sensor: true, layers: 4, mask: 8 });
  world.insert(plate, og.Toggle, { plate: true });
  mesh(world, plate, og.render.boxGeometry(world, { width: 2, height: 0.06, depth: 3 }), stone);
  const rimLong = og.render.boxGeometry(world, { width: 0.08, height: 0.025, depth: 2.7 });
  const rimShort = og.render.boxGeometry(world, { width: 1.7, height: 0.025, depth: 0.08 });
  for (const x of [-0.85, 0.85]) mesh(world, must(world.spawn({ parent: plate, position: { x, y: 0.04, z: 0 } })), rimLong, bronze);
  for (const z of [-1.35, 1.35]) mesh(world, must(world.spawn({ parent: plate, position: { x: 0, y: 0.04, z } })), rimShort, bronze);
  const gate = must(world.spawn({ name: "lodge/gate", position: at(-6.5, 0, 0.9), quaternion: facing }));
  world.insert(gate, og.Door, { toggle: plate });
  const board = og.render.boxGeometry(world, { width: 0.06, height: 1.8, depth: 0.17 });
  const rail = og.render.boxGeometry(world, { width: 0.08, height: 0.1, depth: 1.6 });
  for (let i = 0; i < 8; i++) {
    mesh(world, must(world.spawn({ parent: gate, position: { x: 0, y: 0, z: (i - 3.5) * 0.2 } })), board, timber);
  }
  for (const y of [-0.6, 0.6]) {
    mesh(world, must(world.spawn({ parent: gate, position: { x: 0, y, z: 0 } })), rail, iron);
  }
  // Diagonal timber brace and hinge/latch straps on the yard gate.
  mesh(world, must(world.spawn({ parent: gate, position: { x: 0.02, y: 0, z: 0 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, 0.66) })), og.render.boxGeometry(world, { width: 0.05, height: 0.1, depth: 1.85 }), timber);
  for (const y of [-0.6, 0.6]) {
    mesh(world, must(world.spawn({ parent: gate, position: { x: 0.045, y, z: 0.65 } })), og.render.boxGeometry(world, { width: 0.03, height: 0.12, depth: 0.34 }), iron);
  }
  // Twin stone gateposts flanking the closed gate with clearance for its 90° swing.
  for (const r of [-5.62, -7.56]) {
    const gp = must(world.spawn({ position: at(r, 0, 0.96), quaternion: facing }));
    mesh(world, gp, og.render.boxGeometry(world, { width: 0.42, height: 2.04, depth: 0.42 }), stone);
    mesh(world, must(world.spawn({ parent: gp, position: { x: 0, y: 1.07, z: 0 } })), og.render.boxGeometry(world, { width: 0.5, height: 0.12, depth: 0.5 }), stone);
  }
  // Coastal yard props tucked neatly along the lodge front wall (no colliders) and grass clearing over the courtyard.
  if (barrelModel.ok) {
    for (const [r, o, yaw] of [[3.35, -1.55, 0.4], [4.15, -1.35, 2.1], [-3.85, -1.45, 1.3]] as const) {
      world.instantiate(barrelModel.value, { position: at(r, o, -0.02), quaternion: og.transform.fromHeading(yaw) });
    }
  }
  if (crateModel.ok) {
    world.instantiate(crateModel.value, { position: at(-3.15, -1.55, 0.25), quaternion: og.transform.fromHeading(0.35) });
  }
  const clearing = must(world.spawn({ name: "lodge/yard-clearing", position: at(-1.4, -0.2, 0), quaternion: facing }));
  world.insert(clearing, og.CoverClearing, { size: { x: 4.0, y: 3.0, z: 10.5 } });

  // The lodge's lamp under the door canopy, lit by the lever, with a wrought-iron bracket and hanging lantern model.
  const lamp = must(world.spawn({ name: "lodge/lamp", position: { x: front.at.x + out.x * 0.6, y: front.at.y + 2.22, z: front.at.z + out.z * 0.6 }, quaternion: facing }));
  world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.75, b: 0.45 }, intensity: 0, distance: 10 });
  mesh(world, must(world.spawn({ parent: lamp, position: { x: -0.32, y: 0.14, z: 0 } })), og.render.boxGeometry(world, { width: 0.64, height: 0.035, depth: 0.035 }), iron);
  const doorLantern = og.load.gltf(world, "base/models/lantern");
  if (doorLantern.ok) world.instantiate(doorLantern.value, { name: "lodge/lamp/lantern", parent: lamp, position: { x: 0, y: -0.18, z: 0 }, scale: { x: 1.15, y: 1.15, z: 1.15 } });
  const lampGlow = must(world.spawn({ name: "lodge/lamp/glow", parent: lamp, position: { x: 0, y: -0.05, z: 0 }, scale: { x: 0.001, y: 0.001, z: 0.001 } }));
  const lampGlowMat = og.render.standardMaterial(world, { color: { r: 1, g: 0.85, b: 0.55 }, emissive: { r: 1, g: 0.75, b: 0.42 }, emissiveIntensity: LAMP_LUMINANCE, roughness: 0.2 });
  mesh(world, lampGlow, og.render.sphereGeometry(world, { radius: 0.055 }), lampGlowMat);

  // The warden waits in the study behind its door and walks out into the hall once it opens.
  const into = og.nav.nearest(world, nav.mesh, { x: study.at.x + study.hall.x * 1.6, y: study.at.y, z: study.at.z + study.hall.z * 1.6 }, { x: 0.4, y: 0.6, z: 0.4 });
  if (into === null) throw new Error("the lodge's navmesh has no floor in its hall");
  const warden = must(world.spawn({ name: "warden", position: study.behind }));
  world.insert(warden, og.NavAgent, { nav: nav.mesh, target: into, seeking: true, speed: 2.5, acceleration: 30, stopDistance: 0.3, faceMovement: true });
  world.insert(warden, og.Crowd, { horizon: 1.2 });
  world.insert(warden, og.CoverPusher, { radius: 0.55, height: 1.8, strength: 0.8 });
  const body = traveller(world, warden, "warden/body", 1.05);

  const yardStand = onGround(world, stand.x, stand.z, 0.1);
  // The upper floor: the lowest door of the house above the front door's storey.
  let upperY = front.at.y;
  for (const door of doors.ok ? doors.value : []) {
    const parent = world.get(door, og.Parent);
    const m = og.transform.matrixWorld(world, door);
    if (!parent.ok || !house.ok || parent.value.entity !== house.value.entity || !m.ok) continue;
    const y = og.transform.decompose(m.value).position.y;
    if (y > front.at.y + 2 && (upperY === front.at.y || y < upperY)) upperY = y;
  }
  Object.assign(l, { frontDoor: front.door, frontX: front.at.x, frontY: front.at.y, frontZ: front.at.z, outX: out.x, outZ: out.z, upperY });
  Object.assign(l, { hallStandX: study.stand.x, hallStandY: study.stand.y + 0.1, hallStandZ: study.stand.z, yardStandX: yardStand.x, yardStandY: yardStand.y, yardStandZ: yardStand.z });
  Object.assign(l, { lever, leverArm, hidden, crate, plate, gate, warden, body, lamp, lampGlow, doorX: study.at.x, doorZ: study.at.z, hallX: study.hall.x, hallZ: study.hall.z });
}

/** What og.systems.interact and og.nav did at the lodge: uses counted, the lamp lit by its lever, the gate swung with its door, the warden through the door. */
export const LodgeWatch = defineSystem(
  "LodgeWatch",
  { reads: [Skies, og.Interacted, og.NavLinkReached, og.Toggle, og.Door], writes: [Lodge, og.PointLight, og.RectLight, og.Transform, og.NavAgent, og.Door, og.AnimationGraph], after: ["og.interact"] },
  (_q, time, world) => {
    const lodge = world.resource(Lodge);
    if (!lodge.ok || lodge.value.door === 0) return;
    const l = lodge.value;
    const ours = [l.door, l.lever, l.hidden, l.crate];
    for (const used of world.events(og.Interacted)) {
      if (!ours.includes(used.target)) continue;
      l.interacted += 1;
      og.assert.reachable("something at the lodge is used");
    }
    for (const reached of world.events(og.NavLinkReached)) {
      if (reached.agent !== l.warden) continue;
      l.linkReached += 1;
      og.assert.reachable("the warden goes through the lodge's door");
    }
    // Out in the hall, the warden goes on through the front door into the yard.
    const agent = world.get(l.warden, og.NavAgent);
    if (agent.ok) {
      const v = agent.value.velocity;
      const previous = must(world.get(l.body, og.AnimationGraph)).params[0] ?? 0;
      const scale = must(world.get(l.body, og.Transform)).scale.x;
      must(og.anim.setParams(world, l.body, { speed: og.anim.gaitSpeed(previous, v, time.scaledDt, 30, scale) }));
    }
    if (!l.wardenSentOut && l.yardFound && l.linkReached > 0 && agent.ok && agent.value.status === NAV_ARRIVED) {
      // He opens the front door on his way: its navmesh link opens with it.
      world.set(l.frontDoor, og.Door, { open: true });
      world.set(l.warden, og.NavAgent, { target: { x: l.yardX, y: l.yardY, z: l.yardZ }, seeking: true });
      l.wardenSentOut = true;
    }
    const at = world.get(l.warden, og.Transform);
    if (l.wardenSentOut && at.ok && math.sqrt((at.value.position.x - l.yardX) ** 2 + (at.value.position.z - l.yardZ) ** 2) < YARD_REACHED) {
      og.assert.reachable("the warden walks out of the lodge's front door into the yard");
    }
    const lever = world.get(l.lever, og.Toggle);
    const lit = lever.ok && lever.value.on;
    world.set(l.lamp, og.PointLight, { intensity: lit ? LAMP_INTENSITY : 0 });
    const glowScale = lit ? 1 : 0.001;
    if (l.lampGlow !== 0) world.set(l.lampGlow, og.Transform, { scale: { x: glowScale, y: glowScale, z: glowScale } });
    if (l.leverArm !== 0) world.set(l.leverArm, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, lit ? 0.28 : -0.28) });
    // The entrance admits moonlight (~19 stops below daylight), not lamplight.
    const skies = world.resource(Skies);
    if (skies.ok) {
      const daylight = Math.max(0, math.sin((skies.value.hour - 6) * Math.PI / 12));
      world.set(l.hallLight, og.RectLight, { intensity: 2 ** -19 + daylight * daylight });
    }
    const gate = world.get(l.gate, og.Door);
    const open = gate.ok && gate.value.open;
    if (open !== l.gateSwung) {
      l.gateSwung = open;
      const t = world.get(l.gate, og.Transform);
      if (t.ok) world.set(l.gate, og.Transform, { quaternion: og.transform.fromHeading(og.transform.heading(t.value.quaternion) + (open ? Math.PI / 2 : -Math.PI / 2)) });
    }
  },
);

export function lodgeFacts(world: World) {
  const lodge = world.resource(Lodge);
  const explorer = world.find("explorer");
  const me = explorer === null ? null : world.get(explorer, og.Interactor);
  if (!lodge.ok || lodge.value.door === 0 || !me?.ok) return {};
  const l = lodge.value;
  const things = [l.door, l.lever, l.hidden, l.crate];
  const on = (e: Entity) => {
    const t = world.get(e, og.Toggle);
    return t.ok && t.value.on ? 1 : 0;
  };
  const open = (e: Entity) => {
    const d = world.get(e, og.Door);
    return d.ok && d.value.open ? 1 : 0;
  };
  const warden = world.get(l.warden, og.Transform);
  // Out of the study: more than a metre past its door on the hall's side.
  const past = warden.ok ? (warden.value.position.x - l.doorX) * l.hallX + (warden.value.position.z - l.doorZ) * l.hallZ : 0;
  return {
    focus: me.value.focus === 0 ? 0 : things.indexOf(me.value.focus) + 1 || 9,
    progress: me.value.progress,
    holding: me.value.holding !== 0 ? 1 : 0,
    lodgeUses: l.interacted,
    doorOpen: open(l.door),
    leverOn: on(l.lever),
    hiddenOn: on(l.hidden),
    plateOn: on(l.plate),
    gateOpen: open(l.gate),
    linkReached: l.linkReached,
    // Out of the study: in the hall (sent on to the yard from there) or past its door on the hall's side.
    wardenOut: l.wardenSentOut || past > 1 ? 1 : 0,
    wardenToYard: l.yardFound && warden.ok ? Math.round(math.sqrt((warden.value.position.x - l.yardX) ** 2 + (warden.value.position.z - l.yardZ) ** 2) * 10) / 10 : 99,
  };
}
