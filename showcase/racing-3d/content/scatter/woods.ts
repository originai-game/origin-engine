import { file, ref } from "@origingame/engine/author";
import { circuit } from "../../lib/circuit.ts";

// Leave room beyond the chords for the spline's bends, gates and replay rail.
// The garage and practice grading happen after the trees have been projected.
const exclude = [
  { kind: "path", points: [...circuit, circuit[0]].map(([x, , z]) => ({ x, y: z })), size: 34 },
  { kind: "path", points: [{ x: 0, y: -46 }, { x: 0, y: 10 }], size: 30 },
  { kind: "circle", points: [{ x: 50, y: 52 }], size: 15 },
] as const;

export default file.scatter({
  project: ref("base/terrain/hills"),
  kinds: ["alpine-spruce", "alpine-pine"].map(name => ({
    target: { kind: "model" as const, asset: ref(`base/models/${name}`) },
    role: "collide" as const, collider: { shape: "capsules" as const },
    sway: 1, colorVariation: 0.24, hueVariation: 0.08,
  })),
  layers: [
    { kind: 0, seed: 23, radius: 7, footprint: 3.8, clusterScale: 32, clusterThreshold: 0.58,
      minScale: 0.56, maxScale: 1.14, scaleJitter: 0.12, tilt: 0.05, sink: 0.2, exclude },
    { kind: 1, seed: 71, radius: 5, footprint: 3, clusterScale: 18, clusterThreshold: 0.63,
      minScale: 0.4, maxScale: 1.25, scaleJitter: 0.16, tilt: 0.08, sink: 0.16, exclude },
  ],
});
