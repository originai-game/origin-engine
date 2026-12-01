import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "rim", input: { kind: "material", desc: { color: [0.30, 0.24, 0.14], roughness: 0.28, metalness: 0.72 } } },
      { name: "gem", input: { kind: "material", desc: { color: [1.0, 0.78, 0.18], emissive: [1.0, 0.68, 0.10], emissiveIntensity: 1.5, roughness: 0.16, metalness: 0.2 } } },
      { name: "core", input: { kind: "material", desc: { color: [1.0, 0.98, 0.88], emissive: [1.0, 0.94, 0.76], emissiveIntensity: 1.8, roughness: 0.12 } } },
      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "rim",
            geometry: { kind: "boxGeometry", desc: { width: 1.32, height: 0.16, depth: 0.68 } },
            placements: [{ transform: { position: [0, 0.08, 0] } }],
          },
        },
      },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "gem",
            geometry: { kind: "boxGeometry", desc: { width: 1.18, height: 0.22, depth: 0.54 } },
            placements: [{ transform: { position: [0, 0.24, 0] } }],
          },
        },
      },
      {
        name: "crown",
        input: {
          kind: "part",
          desc: {
            material: "core",
            geometry: { kind: "boxGeometry", desc: { width: 0.92, height: 0.08, depth: 0.18 } },
            placements: [{ transform: { position: [0, 0.38, 0] } }],
          },
        },
      },
    ],
  },
});
