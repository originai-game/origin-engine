// The worked examples of `og api` drawn in a game: the valley (base/terrain/alpine-valley with its
// four textures) with its water, and the village in the town's materials with crates on its street.
//
//   og run . --headless --size 1920x1080 --commands "shot:valley;wait:3;screenshot:valley.png;quit"
//
// Shots: valley, village, crate. `from:x:z:h:tx:tz:th` looks from
// x, z, h metres over the ground at tx, tz, th metres over it.
import { og, defineSystem, defineResource, f32, Vector3 as Vec } from "@origingame/engine";
import type { Vector3, World } from "@origingame/engine";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/** x, z and metres over the ground of the eye, then of what it looks at. */
const SHOTS: Record<string, readonly number[]> = {
  valley: [-200, 200, 90, 20, -20, 0],
  village: [3070, 60, 22, 3030, 18, 0],
  crate: [3032, 22.4, 1.6, 3030.45, 20, 0.75],
};
/** The village stands by itself, past the valley. */
const TOWN: Vector3 = { x: 3000, y: 0, z: 0 };

function ground(world: World, x: number, z: number): number {
  const terrain = must(world.get(world.find("terrain")!, og.Terrain));
  const at = must(og.terrain.sample(world, { data: terrain.data, origin: { x: 0, y: 0, z: 0 }, x, z }));
  return at.inside ? at.height : 0;
}

function view(world: World, [x, z, h, tx, tz, th]: readonly number[]): void {
  const eye = { x: x!, y: ground(world, x!, z!) + h!, z: z! };
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, { x: tx!, y: ground(world, tx!, tz!) + th!, z: tz! });
  camera.fov = 50;
}

/** A camera on its way: from, to, aimed at, seconds (0: none), and how long since it set out. */
const Way = defineResource("Way", { from: Vec(), to: Vec(), at: Vec(), seconds: f32(0), since: f32(0) });
const Ride = defineSystem("Ride", { reads: [], writes: [og.Camera, Way] }, (_q, time, world) => {
  const ride = must(world.resource(Way));
  if (ride.seconds <= 0) return;
  ride.since += time.dt;
  const t = Math.min(ride.since / ride.seconds, 1);
  const mix = (a: number, b: number) => a + (b - a) * t;
  const eye = { x: mix(ride.from.x, ride.to.x), y: mix(ride.from.y, ride.to.y), z: mix(ride.from.z, ride.to.z) };
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, ride.at);
});

export default og.game({
  resources: [Way],
  systems: [Ride],
  commands: {
    shot: (world, [name]) => view(world, SHOTS[name!] ?? SHOTS.valley!),
    ev: (world, [v]) => { must(world.resource(og.RenderSettings)).exposure = Number(v); },
    from: (world, args) => view(world, args.map(Number)),
    // x z h, x z h, the point aimed at x z h, seconds.
    ride: (world, args) => {
      const n = args.map(Number);
      const point = (i: number) => ({ x: n[i]!, y: ground(world, n[i]!, n[i + 1]!) + n[i + 2]!, z: n[i + 1]! });
      const way = must(world.resource(Way));
      way.from = point(0); way.to = point(3); way.at = point(6); way.seconds = n[9]!; way.since = 0;
    },
    top: (world, [x, z, h]) => { const c = must(world.resource(og.Camera)); c.position = { x: Number(x), y: Number(h), z: Number(z) }; c.quaternion = og.transform.lookAt(c.position, { x: Number(x), y: 0, z: Number(z) - 0.5 }); c.fov = 60; },
    lake: (world, [x, z, sx, sz, h]) => {
      const lake = must(world.spawn({ name: "lake", position: { x: Number(x), y: ground(world, Number(x), Number(z)) + Number(h), z: Number(z) } }));
      must(world.insert(lake, og.Water, {}));
      must(world.insert(lake, og.Lake, { size: { x: Number(sx), y: Number(sz) } }));
    },
    wind: (world, [s]) => { must(world.resource(og.Wind)).speed = Number(s); },
    sun: (world, [h, azimuth]) => { const d = must(world.resource(og.DayNight)); d.start = Number(h); d.azimuth = Number(azimuth); },
  },
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/alpine-valley"));
    const terrain = must(world.spawn({ name: "terrain", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(terrain, og.Terrain, { data: info.data }));
    const water = must(world.spawn({ name: "water", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(water, og.Water, {}));
    must(world.insert(water, og.TerrainWater, { terrain }));

    must(world.instantiate(must(og.load.scene(world, "base/scatter/wood")), { name: "wood", position: { x: 0, y: 0, z: 0 } }));
    const meadow = must(world.spawn({ name: "meadow", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(meadow, og.GroundCover, { data: info.data, layers: 3 }));

    must(world.instantiate(must(og.load.scene(world, "base/districts/village")), { name: "village", position: TOWN }));
    const crate = must(og.load.gltf(world, "base/models/crate"));
    for (const [i, [x, y, z, turn]] of ([[0, 0, 0, 0.1], [0.95, 0, 0.15, -0.25], [0.4, 0.8, 0.05, 0.4]] as const).entries())
      must(world.instantiate(crate, { name: `crate/${i}`, position: { x: TOWN.x + 30 + x, y: 0.4 + y, z: 20 + z }, quaternion: og.transform.fromHeading(turn) }));

    const day = must(world.resource(og.DayNight));
    day.enabled = true;
    day.start = 9.5;
    day.speed = 0;
    must(world.resource(og.RenderSettings)).sky = true;
    view(world, SHOTS.valley!);
  },
});
