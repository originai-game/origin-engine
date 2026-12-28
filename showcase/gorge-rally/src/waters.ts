// The valley's waters: the glacial lake, the stream it feeds, and the pools that
// stand in the bog's ruts.
import { og, type Geometry, type World } from "@origingame/engine";
import { SHORE } from "../lib/shore.ts";
import { STAGE } from "../lib/stage.ts";
import { must } from "./must.ts";
import { headingAt, pointAt } from "./course.ts";

/** A level sheet over an outline, in metres about its first point's middle. */
function sheet(world: World, positions: number[], indices: number[]): Geometry {
  return must(og.render.bufferGeometry(world, { positions: new Float32Array(positions), indices: new Uint32Array(indices), physics: false }));
}

export function startWaters(world: World): void {
  const [cx, cz] = STAGE.lake.at as [number, number];
  const lake = must(world.spawn({ name: "lake", position: { x: cx, y: STAGE.lake.level, z: cz } }));
  must(world.insert(lake, og.Water, { medium: "glacial", depth: 12 }));
  const rim = SHORE.flatMap(([x, z]) => [x! - cx, 0, z! - cz]), n = SHORE.length;
  must(world.insert(lake, og.Lake, { exposure: 0.35, geometry: sheet(world, [0, 0, 0, ...rim], SHORE.flatMap((_, i) => [0, 1 + ((i + 1) % n), 1 + i])) }));

  const stream = must(world.spawn({ name: "stream" }));
  must(world.insert(stream, og.Water, { medium: "glacial", depth: 1 }));
  const path = must(og.path.create(world, { kind: "catmullRom", points: STAGE.stream.map(([x, z, y]) => ({ x: x!, y: y! - 0.25, z: z! })) }));
  must(world.insert(stream, og.River, { path, width: STAGE.streamWidth * 1.24, speed: 1.9 }));
}

/** Once the road is known: the water that stands on it in the bog and under the edge of the snow. */
export function startPools(world: World): void {
  standing(world, "pools", STAGE.along.mud[0]! + 24, STAGE.along.mud[1]! + 12, STAGE.bog[3]! + 0.025);
  const [at, reach, level] = STAGE.melt as [number, number, number];
  standing(world, "melt", at - reach - 3, at + reach + 3, level - 0.085);
}

/** A ribbon of standing water along the road, which its ruts and hollows break into pools. It begins where the road has
 * climbed to the water's level and ends where it leaves it. */
function standing(world: World, name: string, from: number, to: number, level: number): void {
  const middle = pointAt(world, (from + to) / 2);
  const positions: number[] = [], indices: number[] = [];
  for (let d = from; d <= to; d += 4) {
    const p = pointAt(world, d), h = headingAt(world, d), k = positions.length / 3;
    for (const side of [-7.5, 7.5]) positions.push(p.x + Math.cos(h) * side - middle.x, 0, p.z - Math.sin(h) * side - middle.z);
    if (d + 4 <= to) indices.push(k, k + 2, k + 1, k + 1, k + 2, k + 3);
  }
  const pools = must(world.spawn({ name, position: { x: middle.x, y: level, z: middle.z } }));
  must(world.insert(pools, og.Water, { medium: "muddy", depth: 0.2, caustics: 0, foamAmount: 0.8, foam: { r: 0.2, g: 0.14, b: 0.085 } }));
  must(world.insert(pools, og.Lake, { exposure: 0, seep: 0.2, geometry: sheet(world, positions, indices) }));
}
