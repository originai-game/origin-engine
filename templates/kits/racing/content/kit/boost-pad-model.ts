import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "pad-base", input: { kind: "material", desc: { color: [0.09, 0.15, 0.24], roughness: 0.45, metalness: 0.5 } } },
      { name: "chevron", input: { kind: "material", desc: { color: [0.16, 0.92, 1.0], emissive: [0.12, 0.82, 1.0], emissiveIntensity: 1.8, roughness: 0.18 } } },
      { name: "accent", input: { kind: "material", desc: { color: [1.0, 0.82, 0.18], emissive: [1.0, 0.72, 0.10], emissiveIntensity: 1.5, roughness: 0.2 } } },
      {
        name: "frame",
        input: {
          kind: "part",
          desc: {
            material: "pad-base",
            geometry: { kind: "boxGeometry", desc: { width: 3.1, height: 0.04, depth: 3.8 } },
            placements: [{ transform: { position: [0, 0.02, 0] } }],
          },
        },
      },
      {
        name: "glow-bars",
        input: {
          kind: "part",
          desc: {
            material: "chevron",
            geometry: { kind: "boxGeometry", desc: { width: 2.4, height: 0.03, depth: 0.34 } },
            placements: [
              { transform: { position: [0, 0.05, -1.05] } },
              { transform: { position: [0, 0.05, 0.0] } },
              { transform: { position: [0, 0.05, 1.05] } },
            ],
          },
        },
      },
      {
        name: "side-rails",
        input: {
          kind: "part",
          desc: {
            material: "accent",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.06, depth: 3.8 } },
            placements: [
              { transform: { position: [-1.48, 0.04, 0] } },
              { transform: { position: [1.48, 0.04, 0] } },
            ],
          },
        },
      },
    ],
  },
});
