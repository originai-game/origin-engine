import { file } from "@origingame/engine/author";
import { procgen } from "@origingame/engine/generate";
import { ASPHALT, circuit, FORD } from "../../lib/circuit.ts";
import { makeHills } from "../../lib/hills.ts";

// Sample the scene's closed Catmull-Rom line every metre, including the ford.
const curve = { closed: true, points: circuit.map(([x, y, z]) => ({ x, y, z })) };
const line = procgen.splineAlong({ curve }, { spacing: 1 });
if (!line.ok) throw new Error(line.reason);
const { instances, count } = line.value;
// PlaceResult: x and z are the first and third floats in each 32-byte station.
const view = new DataView(instances.buffer, instances.byteOffset, instances.byteLength);
const points = Array.from({ length: count }, (_, i) => ({ x: view.getFloat32(i * 32, true), y: view.getFloat32(i * 32 + 8, true) }));
// Grade across the road every three metres, blending into the last stretch.
const grade = points.filter((_, i) => i % 3 === 0).map(centre => ({
  kind: "flatten", strength: 0.6, area: { kind: "circle", centre, radius: 3 }, falloff: 3,
} as const));
points.push(points[0]!);
const centre = points[FORD.metres]!;

export default file.terrain(makeHills([
  ...grade,
  { kind: "paint", layer: ASPHALT, area: { kind: "path", points, width: 5.2 }, falloff: 1.4 },
  // Grade both banks over several wheelbases so the chassis clears the exit.
  { kind: "flatten", area: { kind: "circle", centre, radius: 9.5 }, falloff: 9.5 },
  { kind: "raise", amount: -FORD.depth, area: { kind: "circle", centre, radius: 1.65 }, falloff: 9.35 },
]));
