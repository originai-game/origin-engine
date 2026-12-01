import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "housing", input: { kind: "material", desc: { color: [0.16, 0.20, 0.30], roughness: 0.32, metalness: 0.78 } } },
      { name: "glow", input: { kind: "material", desc: { color: [0.14, 0.86, 1.0], emissive: [0.12, 0.82, 1.0], emissiveIntensity: 1.9, roughness: 0.16 } } },
      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "housing",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.68, radiusBottom: 0.76, height: 0.16, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.08, 0] } }],
          },
        },
      },
      {
        name: "pad",
        input: {
          kind: "part",
          desc: {
            material: "glow",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.52, radiusBottom: 0.56, height: 0.09, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.18, 0] } }],
          },
        },
      },
    ],
  },
});
