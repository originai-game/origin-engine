import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "ring-glow", input: { kind: "material", desc: { color: [1.0, 0.96, 0.72], emissive: [1.0, 0.88, 0.42], emissiveIntensity: 2.4, roughness: 0.12 } } },
      { name: "core-spark", input: { kind: "material", desc: { color: [1.0, 1.0, 1.0], emissive: [0.95, 0.98, 1.0], emissiveIntensity: 2.6, roughness: 0.1 } } },
      {
        name: "outer-ring",
        input: {
          kind: "part",
          desc: {
            material: "ring-glow",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.82, radiusBottom: 0.88, height: 0.1, radialSegments: 16 } },
            placements: [{ transform: { position: [0, 0.16, 0] } }],
          },
        },
      },
      {
        name: "flare-beam",
        input: {
          kind: "part",
          desc: {
            material: "core-spark",
            geometry: { kind: "boxGeometry", desc: { width: 1.55, height: 0.18, depth: 0.22 } },
            placements: [{ transform: { position: [0, 0.34, 0] } }],
          },
        },
      },
    ],
  },
});
