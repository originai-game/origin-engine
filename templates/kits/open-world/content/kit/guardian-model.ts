import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "slate", input: { kind: "material", desc: { color: [0.32, 0.34, 0.42], roughness: 0.65, metalness: 0.25 } } },
      { name: "crimson", input: { kind: "material", desc: { color: [0.82, 0.24, 0.24], roughness: 0.5 } } },
      { name: "eye", input: { kind: "material", desc: { color: [1.0, 0.76, 0.22], emissive: [1.0, 0.48, 0.14], emissiveIntensity: 1.6, roughness: 0.2 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "slate",
            geometry: { kind: "boxGeometry", desc: { width: 0.88, height: 1.32, depth: 0.76 } },
            placements: [{ transform: { position: [0, 0.72, 0] } }],
          },
        },
      },
      {
        name: "pauldrons",
        input: {
          kind: "part",
          desc: {
            material: "crimson",
            geometry: { kind: "boxGeometry", desc: { width: 0.34, height: 0.42, depth: 0.56 } },
            placements: [
              { transform: { position: [-0.58, 1.18, 0] } },
              { transform: { position: [0.58, 1.18, 0] } },
            ],
          },
        },
      },
      {
        name: "visor",
        input: {
          kind: "part",
          desc: {
            material: "eye",
            geometry: { kind: "boxGeometry", desc: { width: 0.48, height: 0.2, depth: 0.18 } },
            placements: [{ transform: { position: [0, 1.12, 0.4] } }],
          },
        },
      },
      {
        name: "crown",
        input: {
          kind: "part",
          desc: {
            material: "eye",
            geometry: { kind: "octahedronGeometry", desc: { radius: 0.22, detail: 0 } },
            placements: [{ transform: { position: [0, 1.68, 0] } }],
          },
        },
      },
    ],
  },
});
