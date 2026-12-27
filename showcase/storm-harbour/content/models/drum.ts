import { file } from "@origingame/engine/author";

// An oil drum, 0.88 m tall about its middle, its rolling hoops and rims proud of it.
const ring = (y: number) => ({ transform: { position: [0, y, 0] as [number, number, number] } });
const tin = (radius: number, height: number) => ({ kind: "cylinderGeometry", desc: { radiusTop: radius, radiusBottom: radius, height, radialSegments: 28 } }) as const;
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "paint", input: { kind: "material", desc: { color: [0.55, 0.1, 0.03], roughness: 0.5, stains: 0.6 } } },
      { name: "can", input: { kind: "part", desc: { material: "paint", geometry: tin(0.285, 0.86) } } },
      { name: "hoops", input: { kind: "part", desc: { material: "paint", geometry: tin(0.3, 0.035), placements: [-0.42, -0.15, 0.15, 0.42].map(ring) } } },
    ],
  },
});
