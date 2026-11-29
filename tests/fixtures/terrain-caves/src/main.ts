// Caves on a cooked hill (og.procgen.terrainVolume): a tunnel into a
// chamber, a sinkhole down into it and an arch on the plain. The terrain
// has the volume's holes; the cave mesh draws with it as an og.TerrainStamp
// and collides as a trimesh. A ball dropped over the sinkhole falls into
// the chamber and lands on its floor; an agent walks from the plain down
// the tunnel into the chamber on the cooked navmesh. README.md says which
// tests read it.
//
//   og run tests/fixtures/terrain-caves --commands "1:key_down:KeyV;1.1:key_up:KeyV;6:quit"
import { og, math, defineResource, defineSystem, f32, u32, NAV_ARRIVED } from "@origingame/engine";
import type { Entity, Vector3, World } from "@origingame/engine";
import { CHAMBER, MOUTH, SHAFT, carve } from "../lib/cave.ts";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** What the playtest reads. */
export const Caves = defineResource("Caves", {
  cut: u32(), ground: f32(), ballY: f32(99), ballSpeed: f32(99), pathBelow: u32(), pathComplete: u32(),
  agentStatus: u32(), agentY: f32(99), agentToChamber: f32(99), view: u32(),
});

/** Camera views, cycled by V: the tunnel mouth, the arch, the chamber. */
const VIEWS: { at: Vector3; look: Vector3 }[] = [
  { at: { x: 7, y: 9, z: -62 }, look: { x: 0, y: 2, z: -40 } },
  { at: { x: -24, y: 4, z: -18 }, look: { x: -38, y: 4, z: 0 } },
  { at: { x: 2, y: 1.8, z: -8 }, look: { x: CHAMBER.x, y: 1.2, z: CHAMBER.z } },
  { at: { x: 22, y: 24, z: -10 }, look: { x: SHAFT.x, y: 10, z: SHAFT.z } },
];

function find(world: World, name: string): Entity {
  const e = world.find(name);
  if (e === null) throw new Error(`no ${name}`);
  return e;
}

function build(world: World): void {
  const info = must(og.terrain.load(world, "base/terrain/hill"));
  const hill = must(world.spawn({ name: "hill" }));
  must(world.insert(hill, og.Terrain, { data: info.data }));
  must(world.insert(hill, og.Collider, { shape: "heightfield", mesh: info.geometry }));

  const cave = carve();
  const caves = must(world.resource(Caves));
  caves.cut = cave.cut;
  const mesh = must(og.render.bufferGeometry(world, { positions: cave.positions, normals: cave.normals, indices: cave.indices, physics: true }));
  const rock = must(world.spawn({ name: "cave" }));
  must(world.insert(rock, og.TerrainStamp, { data: info.data, geometry: mesh, blend: 1.5 }));
  must(world.insert(rock, og.Collider, { shape: "trimesh", mesh }));

  // The ball: dropped 4 m over the hilltop's sinkhole.
  const top = must(og.terrain.sample(world, { data: info.data, origin: { x: 0, y: 0, z: 0 }, x: SHAFT.x, z: SHAFT.z }));
  caves.ground = top.height;
  const ball = must(world.spawn({ name: "ball", position: { x: SHAFT.x, y: top.height + 4, z: SHAFT.z } }));
  must(world.insert(ball, og.RigidBody, { kind: "dynamic", ccd: true, linearDamping: 0.3 }));
  must(world.insert(ball, og.Collider, { shape: "sphere", size: { x: 0.8, y: 0.8, z: 0.8 }, friction: 0.9 }));
  must(world.insert(ball, og.Velocity, {}));
  const sphere = must(og.render.sphereGeometry(world, { radius: 0.4 }));
  must(world.insert(ball, og.Mesh, { geometry: sphere, material: must(og.render.standardMaterial(world, { color: { r: 0.9, g: 0.5, b: 0.1 }, roughness: 0.5 })), castShadow: true }));

  // The walker: from the plain south of the mouth into the chamber.
  const nav = must(og.nav.load(world, "base/nav/caves"));
  const from = must(og.terrain.sample(world, { data: info.data, origin: { x: 0, y: 0, z: 0 }, x: MOUTH.x, z: MOUTH.z - 2 }));
  // Both ends on the floor under them: outside, the tunnel's sunken mouth.
  const floor = (p: Vector3) => {
    const q = og.nav.nearest(world, nav.mesh, p, { x: 1, y: 6, z: 1 });
    if (q === null) throw new Error(`no navmesh floor under ${p.x}, ${p.z}`);
    return q;
  };
  const start = floor({ x: MOUTH.x, y: from.height, z: MOUTH.z - 2 });
  const target = floor(CHAMBER);
  const path = must(og.nav.findPath(world, { nav: nav.mesh, from: start, to: target }));
  caves.pathComplete = path.complete ? 1 : 0;
  // Corners under the hill's surface (over a hole, the surface it was cut
  // from): the path runs inside the rock.
  for (const p of path.points) {
    const g = must(og.terrain.sample(world, { data: info.data, origin: { x: 0, y: 0, z: 0 }, x: p.x, z: p.z }));
    if (p.y < g.height - 2) caves.pathBelow += 1;
  }
  const walker = must(world.spawn({ name: "walker", position: start }));
  must(world.insert(walker, og.NavAgent, { nav: nav.mesh, target, seeking: true, speed: 6, acceleration: 40, stopDistance: 0.5 }));
  const capsule = must(og.render.capsuleGeometry(world, { radius: 0.35, height: 1.1 }));
  const walkerMesh = must(world.spawn({ name: "walker-body", parent: walker, position: { x: 0, y: 0.9, z: 0 } }));
  must(world.insert(walkerMesh, og.Mesh, { geometry: capsule, material: must(og.render.standardMaterial(world, { color: { r: 0.2, g: 0.35, b: 0.8 }, roughness: 0.6 })), castShadow: true }));

  // The sun, and a lamp in the chamber so its walls read in the dark.
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.4, y: -0.75, z: 0.5 }) }));
  must(world.insert(sun, og.DirectionalLight, { intensity: 2.6, castShadow: true }));
  const lamp = must(world.spawn({ name: "lamp", position: { x: CHAMBER.x, y: CHAMBER.y + 2.5, z: CHAMBER.z } }));
  must(world.insert(lamp, og.PointLight, { intensity: 120, distance: 24, color: { r: 1, g: 0.8, b: 0.55 } }));
  must(world.resource(og.RenderSettings)).sky = true;
  aim(world, 0);
}

function aim(world: World, view: number): void {
  const v = VIEWS[view % VIEWS.length]!;
  const cam = must(world.resource(og.Camera));
  cam.position = v.at;
  cam.quaternion = og.transform.lookAt(v.at, v.look);
}

/** V steps to the next view. */
const View = defineSystem("View", { reads: [og.Input], writes: [Caves, og.Camera] }, (_q, _t, world) => {
  const input = must(world.resource(og.Input));
  if (!input.justPressed("KeyV")) return;
  const caves = must(world.resource(Caves));
  caves.view += 1;
  aim(world, caves.view);
});

/** The ball and the walker, as the playtest reads them. */
const Watch = defineSystem("Watch", { reads: [og.Transform, og.Velocity, og.NavAgent], writes: [Caves] }, (_q, _t, world) => {
  const caves = must(world.resource(Caves));
  const ball = find(world, "ball");
  const y = must(world.get(ball, og.Transform)).position.y;
  const v = must(world.get(ball, og.Velocity)).linear;
  caves.ballY = y;
  caves.ballSpeed = math.sqrt(v.x * v.x + v.y * v.y + v.z * v.z);
  og.assert.always(y > CHAMBER.y - 4, "the ball never falls through the cave floor", { y });
  const walker = find(world, "walker");
  const p = must(world.get(walker, og.Transform)).position;
  caves.agentY = p.y;
  caves.agentToChamber = math.sqrt((p.x - CHAMBER.x) ** 2 + (p.z - CHAMBER.z) ** 2);
  caves.agentStatus = must(world.get(walker, og.NavAgent)).status;
  og.assert.sometimes(caves.agentStatus === NAV_ARRIVED, "the walker reaches the chamber");
});

export default og.game({
  tick: 60,
  seed: 1,
  look: "base/looks/caves",
  resources: [Caves],
  systems: [View, Watch],
  start: build,
  facts: (world) => {
    const c = world.resource(Caves);
    if (!c.ok) return {};
    const v = c.value;
    return {
      cut: v.cut, ground: v.ground, ballY: v.ballY, ballSpeed: v.ballSpeed, pathBelow: v.pathBelow,
      pathComplete: v.pathComplete, agentStatus: v.agentStatus, agentY: v.agentY, agentToChamber: v.agentToChamber,
    };
  },
});
