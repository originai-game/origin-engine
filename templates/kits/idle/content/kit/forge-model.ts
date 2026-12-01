import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "iron", input: { kind: "material", desc: { color: [0.22, 0.25, 0.30], roughness: 0.45, metalness: 0.72 } } },
      { name: "copper", input: { kind: "material", desc: { color: [0.84, 0.48, 0.22], roughness: 0.34, metalness: 0.76 } } },
      { name: "glow", input: { kind: "material", desc: { color: [1.0, 0.72, 0.20], emissive: [1.0, 0.62, 0.12], emissiveIntensity: 1.6, roughness: 0.22 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 1.05, radiusBottom: 1.32, height: 0.72, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.36, 0] } }],
          },
        },
      },
      {
        name: "furnace-waist",
        input: {
          kind: "part",
          desc: {
            material: "copper",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.88, radiusBottom: 1.02, height: 0.45, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.9, 0] } }],
          },
        },
      },
      {
        name: "buttress-x",
        input: {
          kind: "part",
          desc: {
            material: "copper",
            geometry: { kind: "boxGeometry", desc: { width: 2.35, height: 0.85, depth: 0.26 } },
            placements: [{ transform: { position: [0, 0.52, 0] } }],
          },
        },
      },
      {
        name: "buttress-z",
        input: {
          kind: "part",
          desc: {
            material: "copper",
            geometry: { kind: "boxGeometry", desc: { width: 0.26, height: 0.85, depth: 2.35 } },
            placements: [{ transform: { position: [0, 0.52, 0] } }],
          },
        },
      },
      {
        name: "cradle-ring",
        input: {
          kind: "part",
          desc: {
            material: "glow",
            geometry: { kind: "torusGeometry", desc: { radius: 0.84, tube: 0.08, radialSegments: 8, tubularSegments: 20 } },
            placements: [{ transform: { position: [0, 1.15, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
    ],
  },
});
