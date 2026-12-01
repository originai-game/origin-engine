import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "steel", input: { kind: "material", desc: { color: [0.30, 0.34, 0.40], roughness: 0.45, metalness: 0.72 } } },
      { name: "hazard", input: { kind: "material", desc: { color: [0.96, 0.56, 0.14], roughness: 0.36, metalness: 0.2 } } },
      { name: "ore", input: { kind: "material", desc: { color: [1.0, 0.78, 0.24], emissive: [1.0, 0.58, 0.10], emissiveIntensity: 1.4, roughness: 0.22 } } },
      {
        name: "base-plate",
        input: {
          kind: "part",
          desc: {
            material: "steel",
            geometry: { kind: "boxGeometry", desc: { width: 1.35, height: 0.24, depth: 1.35 } },
            placements: [{ transform: { position: [0, 0.12, 0] } }],
          },
        },
      },
      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "steel",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 1.65, depth: 0.18 } },
            placements: [
              { transform: { position: [-0.52, 0.94, -0.52] } },
              { transform: { position: [0.52, 0.94, -0.52] } },
              { transform: { position: [-0.52, 0.94, 0.52] } },
              { transform: { position: [0.52, 0.94, 0.52] } },
            ],
          },
        },
      },
      {
        name: "gantry-cap",
        input: {
          kind: "part",
          desc: {
            material: "hazard",
            geometry: { kind: "boxGeometry", desc: { width: 1.42, height: 0.28, depth: 1.42 } },
            placements: [{ transform: { position: [0, 1.82, 0] } }],
          },
        },
      },
      {
        name: "hopper-glow",
        input: {
          kind: "part",
          desc: {
            material: "ore",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.42, radiusBottom: 0.32, height: 0.28, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.34, 0] } }],
          },
        },
      },
    ],
  },
});
