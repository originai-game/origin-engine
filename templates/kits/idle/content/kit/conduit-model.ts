import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "obsidian", input: { kind: "material", desc: { color: [0.18, 0.18, 0.28], roughness: 0.36, metalness: 0.65 } } },
      { name: "gold", input: { kind: "material", desc: { color: [0.92, 0.76, 0.34], roughness: 0.26, metalness: 0.85 } } },
      { name: "rune", input: { kind: "material", desc: { color: [0.68, 0.38, 1.0], emissive: [0.58, 0.26, 1.0], emissiveIntensity: 1.6, roughness: 0.2 } } },
      {
        name: "pedestal",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.48, radiusBottom: 0.72, height: 0.95, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.48, 0] } }],
          },
        },
      },
      {
        name: "trim",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "torusGeometry", desc: { radius: 0.56, tube: 0.06, radialSegments: 6, tubularSegments: 16 } },
            placements: [{ transform: { position: [0, 0.95, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "prongs",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 1.15, depth: 0.16 } },
            placements: [
              { transform: { position: [0, 1.48, -0.44] } },
              { transform: { position: [0.38, 1.48, 0.22] } },
              { transform: { position: [-0.38, 1.48, 0.22] } },
            ],
          },
        },
      },
      {
        name: "rune-core",
        input: {
          kind: "part",
          desc: {
            material: "rune",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.26, radiusBottom: 0.26, height: 0.14, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 1.02, 0] } }],
          },
        },
      },
    ],
  },
});
