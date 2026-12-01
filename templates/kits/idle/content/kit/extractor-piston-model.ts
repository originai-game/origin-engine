import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "brass", input: { kind: "material", desc: { color: [0.88, 0.68, 0.28], roughness: 0.28, metalness: 0.82 } } },
      { name: "bit", input: { kind: "material", desc: { color: [0.84, 0.88, 0.92], roughness: 0.24, metalness: 0.88 } } },
      { name: "collar", input: { kind: "material", desc: { color: [1.0, 0.68, 0.16], emissive: [1.0, 0.58, 0.10], emissiveIntensity: 1.7, roughness: 0.2 } } },
      {
        name: "shaft",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.18, radiusBottom: 0.18, height: 1.15, radialSegments: 10 } },
            placements: [{ transform: { position: [0, 0.55, 0] } }],
          },
        },
      },
      {
        name: "energy-collar",
        input: {
          kind: "part",
          desc: {
            material: "collar",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.30, radiusBottom: 0.30, height: 0.22, radialSegments: 10 } },
            placements: [{ transform: { position: [0, 0.22, 0] } }],
          },
        },
      },
      {
        name: "drill-bit",
        input: {
          kind: "part",
          desc: {
            material: "bit",
            geometry: { kind: "coneGeometry", desc: { radius: 0.28, height: 0.58, radialSegments: 8 } },
            placements: [{ transform: { position: [0, -0.28, 0], quaternion: [1, 0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
