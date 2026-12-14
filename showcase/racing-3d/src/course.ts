// The circuit laid over the hills when a race starts: the circuit scene's
// racing line (a plan over the ground) smoothed and painted into the terrain
// as a gravel road, raised onto the ground as the line the pilots, the rail
// camera and the debug view follow (og.path), the four gates (sensors) that
// time a lap (the start and finish, then three checkpoints), a tunnel round
// the scene's echo and a reflection probe at the start.
import { Path, defineComponent, defineResource, defineSystem, f32, og, u32, vec3, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";
import { groundAt } from "./hills.ts";
import { must, named } from "./must.ts";

/** The gates round a lap, the start and finish first. */
export const GATES = 4;
/** The terrain layer the road is painted with (content/terrain/hills.ts). */
const GRAVEL = 2;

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
  const data = must(world.get(named(world, "hills"), og.Terrain)).data;
  const span = must(og.path.length(world, plan));
  // The road: each stretch eased towards the ground it crosses, then gravelled.
  const steps = Math.round(span / 3);
  for (let i = 0; i < steps; i++) {
    const p = must(og.path.sample(world, plan, i / steps)).position;
    must(og.terrain.edit(world, data, { mode: "flatten", center: { x: p.x, y: groundAt(world, p.x, p.z), z: p.z }, radius: 6, strength: 0.6, falloff: 0.5 }));
  }
  for (let i = 0; i < steps; i++) {
    const p = must(og.path.sample(world, plan, i / steps)).position;
    must(og.terrain.edit(world, data, { mode: "paint", layer: GRAVEL, center: p, radius: 4, strength: 1, falloff: 0.35 }));
  }
  // The line on the ground, half a metre up.
  const points: Vector3[] = [];
  for (let i = 0; i < 64; i++) {
    const p = must(og.path.sample(world, plan, i / 64)).position;
    points.push({ x: p.x, y: groundAt(world, p.x, p.z) + 0.5, z: p.z });
  }
  course.line = must(og.path.create(world, { points, closed: true }));
  course.length = must(og.path.length(world, course.line));
  course.laid = 1;
  og.assert.always(must(og.terrain.sample(world, { data, x: points[0]!.x, z: points[0]!.z })).layer === GRAVEL, "the start of the road is gravel");

  const box = must(og.render.boxGeometry(world, {}));
  const post = must(og.render.standardMaterial(world, { color: { r: 0.85, g: 0.85, b: 0.82 }, roughness: 0.6 }));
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
  for (let i = 0; i < GATES; i++) {
    const at = along(world, (i / GATES) * course.length);
    const gate = must(world.spawn({ name: `gate-${i}`, parent: root, position: { x: at.position.x, y: at.position.y + 2, z: at.position.z }, quaternion: at.quaternion }));
    must(world.insert(gate, og.RigidBody, { kind: "fixed" }));
    must(world.insert(gate, og.Collider, { shape: "box", size: { x: 16, y: 6, z: 1.5 }, sensor: true }));
    must(world.insert(gate, Gate, { index: i }));
    for (const side of [-1, 1]) {
      const bottom = footing(at, side * 8, 0) - 2;
      const p = must(world.spawn({ name: `gate-${i}/post-${side < 0 ? "l" : "r"}`, parent: gate, position: { x: side * 8, y: (3 + bottom) / 2, z: 0 }, scale: { x: 0.3, y: 3 - bottom, z: 0.3 } }));
      must(world.insert(p, og.Mesh, { geometry: box, material: post, castShadow: true }));
    }
    const banner = must(world.spawn({ name: `gate-${i}/banner`, parent: gate, position: { x: 0, y: 3.2, z: 0 }, scale: { x: 16.3, y: 0.7, z: 0.15 } }));
    must(world.insert(banner, og.Mesh, { geometry: box, material: i === 0 ? finish : check, castShadow: true }));
  }
  // The tunnel round the circuit scene's echo (its og.ReverbZone): two walls and a roof over the road.
  const echo = must(world.get(named(world, "tunnel-echo"), og.Transform)).position;
  const mouth = must(og.path.nearest(world, course.line, echo));
  const bore = along(world, mouth.t * course.length);
  const stone = must(og.render.standardMaterial(world, { color: { r: 0.42, g: 0.4, b: 0.37 }, roughness: 0.95 }));
  const tunnel = must(world.spawn({ name: "tunnel", parent: root, position: bore.position, quaternion: bore.quaternion }));
  for (const [part, x, w] of [["wall-l", 5.2, 0.6], ["wall-r", -5.2, 0.6], ["roof", 0, 11]] as const) {
    const bottom = part === "roof" ? 4.35 : footing(bore, x, 7);
    const top = part === "roof" ? 4.85 : 4.4;
    const piece = must(world.spawn({ name: `tunnel/${part}`, parent: tunnel, position: { x, y: (bottom + top) / 2, z: 0 }, scale: { x: w, y: top - bottom, z: 14 } }));
    must(world.insert(piece, og.Mesh, { geometry: box, material: stone, castShadow: true }));
    must(world.insert(piece, og.RigidBody, { kind: "fixed" }));
    must(world.insert(piece, og.Collider, { shape: "box", size: { x: 1, y: 1, z: 1 } }));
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
  let last = must(og.path.sample(world, course.line, 0)).position;
  for (let i = 1; i <= steps; i++) {
    const next = must(og.path.sample(world, course.line, (i % steps) / steps)).position;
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
