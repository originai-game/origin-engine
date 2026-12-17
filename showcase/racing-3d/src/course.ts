// The circuit laid over the hills when a race starts: the circuit scene's
// racing line (a plan over the ground) smoothed and painted into the terrain
// as asphalt, raised onto the ground as the line the pilots, the rail
// camera and the debug view follow (og.path), the four gates (sensors) that
// time a lap (the start and finish, then three checkpoints), a tunnel round
// the scene's echo and a reflection probe at the start.
import { Path, defineComponent, defineResource, defineSystem, f32, og, u32, vec3, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";
import { ASPHALT, circuit } from "../lib/circuit.ts";
import { groundAt } from "./hills.ts";
import { must, named } from "./must.ts";

/** The gates round a lap, the start and finish first. */
export const GATES = 4;

/** The circuit once laid: its raised line and that line's length; `drawn` while the debug view draws the line. */
export const Course = defineResource("Course", { line: Path(), length: f32(), laid: u32(), drawn: u32() });
/** A gate round the lap (0 the start and finish), a sensor across the road. */
export const Gate = defineComponent("Gate", { index: u32() });

/** Where on the course a point at `metres` along the line lies: its position, its heading, and its left. */
export function along(world: World, metres: number): { position: Vector3; quaternion: Quaternion; left: Vector3 } {
  const course = must(world.resource(Course));
  const t = (((metres / course.length) % 1) + 1) % 1;
  const s = must(og.path.sample(world, course.line, t));
  const ahead = { x: s.position.x + s.tangent.x, y: s.position.y, z: s.position.z + s.tangent.z };
  return { position: s.position, quaternion: og.transform.face(s.position, ahead), left: { x: s.tangent.z, y: 0, z: -s.tangent.x } };
}

/** Evenly spaced samples of a closed loop, without duplicating the seam. */
export function sampleLoop(world: World, path: Path, steps: number) {
  return must(og.path.sampleMany(world, path, Float32Array.from({ length: steps }, (_, i) => i / steps)));
}

/** How far along the line a point is, 0 to 1. */
export function progressAt(world: World, point: Vector3): number {
  return must(og.path.nearest(world, must(world.resource(Course)).line, point)).t;
}

/** Lay the course (once): the road, the line and the gates, under a `course` entity it answers. */
export function layCourse(world: World): Entity {
  const laid = world.find("course");
  if (laid !== null) return laid;
  const root = must(world.spawn({ name: "course" }));
  const course = must(world.resource(Course));
  const plan = must(og.path.find(world, "racing-line"));
  // Keep the same body for wheel contacts and surface rays. Sample the new
  // heightfield for the racing line and gates, including the ford.
  const hills = named(world, "hills");
  const [x, , z] = circuit[3];
  const practice = must(world.get(hills, og.Terrain)).data;
  og.assert.always(must(og.terrain.sample(world, { data: practice, x, z })).layer !== ASPHALT, "free drive leaves the far bend unpaved");
  const { data, geometry } = must(og.terrain.load(world, "base/terrain/race"));
  must(world.set(hills, og.Terrain, { data }));
  must(world.set(hills, og.Collider, { mesh: geometry }));
  og.assert.always(must(og.terrain.sample(world, { data, x, z })).layer === ASPHALT, "the race paves the far bend");
  // The line on the ground, half a metre up.
  const steps = 64;
  const { positions } = sampleLoop(world, plan, steps);
  const xz = new Float32Array(2 * steps);
  for (let i = 0; i < steps; i++) {
    xz[2 * i] = positions[3 * i]!;
    xz[2 * i + 1] = positions[3 * i + 2]!;
  }
  const { heights } = must(og.terrain.samplePoints(world, { data, xz }));
  const points = Array.from(heights, (height, i) => ({ x: xz[2 * i]!, y: height + 0.5, z: xz[2 * i + 1]! }));
  course.line = must(og.path.create(world, { points, closed: true }));
  course.length = must(og.path.length(world, course.line));
  course.laid = 1;
  og.assert.always(must(og.terrain.sample(world, { data, x: points[0]!.x, z: points[0]!.z })).layer === ASPHALT, "the start of the road is paved");

  const box = must(og.render.boxGeometry(world, {}));
  const post = must(og.render.standardMaterial(world, { color: { r: 0.08, g: 0.11, b: 0.15 }, metalness: 0.65, roughness: 0.38 }));
  const truss = must(og.render.standardMaterial(world, { color: { r: 0.34, g: 0.38, b: 0.43 }, metalness: 0.72, roughness: 0.34 }));
  const finish = must(og.render.standardMaterial(world, { color: { r: 0.95, g: 0.95, b: 0.95 }, emissive: { r: 0.6, g: 0.6, b: 0.6 } }));
  const check = must(og.render.standardMaterial(world, { color: { r: 1, g: 0.6, b: 0.1 }, emissive: { r: 0.8, g: 0.4, b: 0.05 } }));
  // The racing line floats above the centre of the road. Sink supports into
  // the lowest ground along their own footprint, keeping their tops level.
  function footing(pose: ReturnType<typeof along>, x: number, halfDepth: number): number {
    let bottom = 0;
    for (let z = -halfDepth; z <= halfDepth; z++) {
      const p = vec3.add(pose.position, vec3.applyQuaternion({ x, y: 0, z }, pose.quaternion));
      bottom = Math.min(bottom, groundAt(world, p.x, p.z) - p.y - 0.2);
    }
    return bottom;
  }
  const strutRotPos = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, 0.68);
  const strutRotNeg = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.68);
  for (let i = 0; i < GATES; i++) {
    const at = along(world, (i / GATES) * course.length);
    const gate = must(world.spawn({ name: `gate-${i}`, parent: root, position: { x: at.position.x, y: at.position.y + 2, z: at.position.z }, quaternion: at.quaternion }));
    must(world.insert(gate, og.RigidBody, { kind: "fixed" }));
    must(world.insert(gate, og.Collider, { shape: "box", size: { x: 16, y: 6, z: 1.5 }, sensor: true }));
    must(world.insert(gate, Gate, { index: i }));
    for (const side of [-1, 1]) {
      const bottom = footing(at, side * 8, 0) - 2;
      const h = 3.6 - bottom;
      const cy = (3.6 + bottom) / 2;
      // Twin steel truss columns with cross-bracing per side.
      const p = must(world.spawn({ name: `gate-${i}/post-${side < 0 ? "l" : "r"}`, parent: gate, position: { x: side * 8, y: cy, z: -0.26 }, scale: { x: 0.16, y: h, z: 0.16 } }));
      must(world.insert(p, og.Mesh, { geometry: box, material: truss, castShadow: true }));
      const p2 = must(world.spawn({ parent: gate, position: { x: side * 8, y: cy, z: 0.26 }, scale: { x: 0.16, y: h, z: 0.16 } }));
      must(world.insert(p2, og.Mesh, { geometry: box, material: truss, castShadow: true }));
      const plinth = must(world.spawn({ parent: gate, position: { x: side * 8, y: bottom + 0.5, z: 0 }, scale: { x: 0.44, y: 1.0, z: 0.88 } }));
      must(world.insert(plinth, og.Mesh, { geometry: box, material: post, castShadow: true }));
      for (let k = 0; k < 4; k++) {
        const y = bottom + 1.1 + k * 0.72;
        if (y > 2.7) break;
        const brace = must(world.spawn({ parent: gate, position: { x: side * 8, y, z: 0 }, quaternion: k % 2 === 0 ? strutRotPos : strutRotNeg, scale: { x: 0.08, y: 0.08, z: 0.76 } }));
        must(world.insert(brace, og.Mesh, { geometry: box, material: truss, castShadow: true }));
      }
    }
    const banner = must(world.spawn({ name: `gate-${i}/banner`, parent: gate, position: { x: 0, y: 3.2, z: 0 }, scale: { x: 16.3, y: 0.96, z: 0.48 } }));
    must(world.insert(banner, og.Mesh, { geometry: box, material: post, castShadow: true }));
    // Upper galvanized steel truss chord spanning above the timing board.
    const topChord = must(world.spawn({ parent: gate, position: { x: 0, y: 3.85, z: 0 }, scale: { x: 16.5, y: 0.12, z: 0.56 } }));
    must(world.insert(topChord, og.Mesh, { geometry: box, material: truss, castShadow: true }));
    for (let x = -7.2; x <= 7.2; x += 1.6) {
      const vStrut = must(world.spawn({ parent: gate, position: { x, y: 3.74, z: 0 }, scale: { x: 0.09, y: 0.34, z: 0.48 } }));
      must(world.insert(vStrut, og.Mesh, { geometry: box, material: truss, castShadow: true }));
    }
    for (const side of [-1, 1]) {
      const rim = must(world.spawn({ parent: gate, position: { x: 0, y: 3.2 + side * 0.48, z: 0 }, scale: { x: 16.4, y: 0.09, z: 0.54 } }));
      must(world.insert(rim, og.Mesh, { geometry: box, material: check }));
      for (let j = 0; j < 6; j++) {
        const tile = must(world.spawn({ parent: gate, position: { x: side * (7.7 - j * 0.42), y: 2.99 + (j % 2) * 0.42, z: 0 }, scale: { x: 0.42, y: 0.42, z: 0.56 } }));
        must(world.insert(tile, og.Mesh, { geometry: box, material: finish }));
      }
    }
  }
  // A continuous vaulted lining around the scene's echo. The inside of the
  // arch is also the collision surface, including the shoulders of the bore.
  const echo = must(world.get(named(world, "tunnel-echo"), og.Transform)).position;
  const mouth = must(og.path.nearest(world, course.line, echo));
  const bore = along(world, mouth.t * course.length);
  const concreteMap = must(og.load.texture(world, "base/textures/concrete-diff"));
  const stone = must(og.render.standardMaterial(world, {
    map: concreteMap,
    mapRepeat: { x: 0.28, y: 0.28 },
    color: { r: 0.78, g: 0.80, b: 0.83 },
    roughness: 0.9,
  }));
  const shoulderMat = must(og.render.standardMaterial(world, {
    map: concreteMap,
    mapRepeat: { x: 1.5, y: 7 },
    color: { r: 0.66, g: 0.68, b: 0.71 },
    roughness: 0.88,
  }));
  const tunnel = must(world.spawn({ name: "tunnel", parent: root, position: bore.position, quaternion: bore.quaternion }));
  const base = Math.min(footing(bore, -5.2, 8), footing(bore, 5.2, 8));
  // Concrete service walkways covering the grass strips inside the tunnel walls.
  for (const side of [-1, 1]) {
    const walkway = must(world.spawn({ parent: tunnel, position: { x: side * 4.42, y: -0.40, z: 0 }, scale: { x: 1.44, y: 0.84, z: 14.2 } }));
    must(world.insert(walkway, og.Mesh, { geometry: box, material: shoulderMat, receiveShadow: true }));
  }
  function arch(radius: number) {
    const points = [{ x: radius, y: base }];
    for (let i = 0; i <= 24; i++) {
      const a = Math.PI * i / 24;
      points.push({ x: radius * Math.cos(a), y: 1.65 + (radius - 1.9) * Math.sin(a) });
    }
    points.push({ x: -radius, y: base });
    return points;
  }
  const shell = must(og.render.extrudeGeometry(world, { shapes: [...arch(5.6), ...arch(4.9).reverse()], depth: 14, bevelEnabled: false }));
  const roof = must(world.spawn({ name: "tunnel/roof", parent: tunnel, position: { x: 0, y: 0, z: -7 } }));
  must(world.insert(roof, og.Mesh, { geometry: shell, material: stone, castShadow: true, receiveShadow: true }));
  must(world.insert(roof, og.RigidBody, { kind: "fixed" }));
  must(world.insert(roof, og.Collider, { shape: "trimesh", mesh: shell }));
  // Cut the same bore through the outcrop. Recess its faces behind the
  // concrete portals and overlap the lining so daylight cannot show through.
  const cliff = [
    { x: 16, y: base - 3 }, { x: 13, y: 2 }, { x: 12, y: 5.2 }, { x: 9, y: 6.6 },
    { x: 8, y: 8.8 }, { x: 6, y: 9.1 }, { x: 3, y: 7.4 }, { x: -1, y: 6.8 },
    { x: -4, y: 7.1 }, { x: -7, y: 5.9 }, { x: -9, y: 3.4 }, { x: -12, y: 2.6 },
    { x: -15, y: base - 3 }, ...arch(5.4).reverse(),
  ];
  const ridge = must(og.render.extrudeGeometry(world, { shapes: cliff, depth: 11.5, bevelEnabled: false }));
  const repeat = { x: 0.12, y: 0.12 };
  const rock = must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/rock_face_03_grey_1k")), mapRepeat: repeat,
    normalMap: must(og.load.texture(world, "base/textures/rock_face_03_nor_gl_1k")), normalMapRepeat: repeat, roughness: 0.94,
  }));
  const outcrop = must(world.spawn({ name: "tunnel/ridge", parent: tunnel, position: { x: 0, y: 0, z: -5.75 } }));
  must(world.insert(outcrop, og.Mesh, { geometry: ridge, material: rock, castShadow: true, receiveShadow: true }));
  must(world.insert(outcrop, og.RigidBody, { kind: "fixed" }));
  must(world.insert(outcrop, og.Collider, { shape: "trimesh", mesh: ridge }));
  const rib = must(og.render.extrudeGeometry(world, { shapes: [...arch(5.8), ...arch(4.87).reverse()], depth: 0.32, bevelEnabled: false }));
  for (const z of [-7, -3.5, 0, 3.5, 7]) {
    const ring = must(world.spawn({ parent: tunnel, position: { x: 0, y: 0, z: z - 0.16 } }));
    must(world.insert(ring, og.Mesh, { geometry: rib, material: post, castShadow: true }));
    for (const side of [-1, 1]) {
      const strip = must(world.spawn({ parent: tunnel, position: { x: side * 4.84, y: 0.55, z: z * 0.8 }, scale: { x: 0.1, y: 0.14, z: 2.8 } }));
      must(world.insert(strip, og.Mesh, { geometry: box, material: check }));
    }
    const lamp = must(world.spawn({ parent: tunnel, position: { x: 0, y: 4.46, z }, scale: { x: 2.2, y: 0.08, z: 0.26 } }));
    must(world.insert(lamp, og.Mesh, { geometry: box, material: finish }));
    if (Math.abs(z) === 3.5) must(world.insert(lamp, og.PointLight, { color: { r: 0.78, g: 0.87, b: 1 }, intensity: 95, distance: 7 }));
  }

  // The start's reflections for the cars' paint, renewed as they pass.
  const start = along(world, 0);
  const probe = must(world.spawn({ name: "probe", parent: root, position: { x: start.position.x, y: start.position.y + 2, z: start.position.z } }));
  must(world.insert(probe, og.ReflectionProbe, { mode: "realtime", intervalTicks: 30, resolution: 64 }));
  og.assert.reachable("the course is laid");
  return root;
}

/** The debug view (og.debug, gone from published builds): the racing line and each car's way to it. */
export const DebugLine = defineSystem("DebugLine", { reads: [Course], access: { read: [og.Transform] } }, (_q, _t, world) => {
  const course = must(world.resource(Course));
  if (course.laid === 0 || course.drawn === 0) return;
  const steps = 96;
  const { positions } = sampleLoop(world, course.line, steps);
  const point = (i: number) => ({ x: positions[3 * i]!, y: positions[3 * i + 1]!, z: positions[3 * i + 2]! });
  let last = point(0);
  for (let i = 1; i <= steps; i++) {
    const next = point(i % steps);
    og.debug.line(world, last, next, { color: { r: 0.2, g: 0.9, b: 1 } });
    last = next;
  }
  for (const name of ["car", "rival"]) {
    const car = world.find(name);
    if (car === null) continue;
    const at = must(world.get(car, og.Transform)).position;
    og.debug.line(world, at, must(og.path.nearest(world, course.line, at)).position, { color: { r: 1, g: 0.4, b: 0.2 } });
  }
});

export const courseCommands = {
  /** `racingline[:off]`: draw the racing line (development builds). */
  racingline: (world: World, [mode = "on"]: readonly string[]) => {
    must(world.resource(Course)).drawn = mode === "off" ? 0 : 1;
  },
};

export function courseFacts(world: World) {
  const course = must(world.resource(Course));
  return { courseLaid: course.laid, courseLength: Math.round(course.length) };
}
