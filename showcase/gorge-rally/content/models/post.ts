import { file } from "@origingame/engine/author";

const tube = (radiusTop: number, radiusBottom: number, height: number) => ({ kind: "cylinderGeometry", desc: { radiusTop, radiusBottom, height, radialSegments: 14 } }) as const;

// A road marker: a round of pine set in the verge, limed white, with a tarred
// foot and the stage's orange band near its top.
export default file.model({ kind: "geometry", desc: { options: { lods: [1, 0.4] }, items: [
  { name: "lime", input: { kind: "material", desc: { color: [0.62, 0.6, 0.54], roughness: 0.85 } } },
  { name: "tar", input: { kind: "material", desc: { color: [0.035, 0.03, 0.027], roughness: 0.8 } } },
  { name: "band", input: { kind: "material", desc: { color: [0.78, 0.17, 0.025], roughness: 0.55 } } },
  { name: "foot", input: { kind: "part", desc: { geometry: tube(0.066, 0.07, 0.7), material: "tar", placements: [{ transform: { position: [0, -0.05, 0] } }] } } },
  { name: "shaft", input: { kind: "part", desc: { geometry: tube(0.062, 0.066, 0.75), material: "lime", placements: [{ transform: { position: [0, 0.675, 0] } }] } } },
  { name: "ring", input: { kind: "part", desc: { geometry: tube(0.066, 0.066, 0.14), material: "band", placements: [{ transform: { position: [0, 0.86, 0] } }] } } },
  { name: "cap", input: { kind: "part", desc: { geometry: tube(0.03, 0.062, 0.05), material: "lime", placements: [{ transform: { position: [0, 1.075, 0] } }] } } },
] } });
