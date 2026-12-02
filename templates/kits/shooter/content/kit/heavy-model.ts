import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "plate", input: { kind: "material", desc: { color: [0.36, 0.2, 0.56], roughness: 0.48, metalness: 0.45 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.22, 0.25, 0.32], roughness: 0.42, metalness: 0.6 } } },
      { name: "visor", input: { kind: "material", desc: { color: [1, 0.46, 0.18], roughness: 0.25 } } },
      {
        name: "hull",
        input: {
          kind: "part",
          desc: {
            material: "plate",
            geometry: { kind: "boxGeometry", desc: { width: 1.28, height: 1.56, depth: 1.08 } },
            placements: [{ transform: { position: [0, 0.78, 0] } }],
          },
        },
      },
      {
        name: "pauldrons",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.58, depth: 1.16 } },
            placements: [
              { transform: { position: [-0.74, 1.32, 0] } },
              { transform: { position: [0.74, 1.32, 0] } },
            ],
          },
        },
      },
      {
        name: "visor-slit",
        input: {
          kind: "part",
          desc: {
            material: "visor",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 0.24, depth: 0.16 } },
            placements: [{ transform: { position: [0, 1.24, 0.56] } }],
          },
        },
      },
      {
        name: "cannon",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 0.24, depth: 0.75 } },
            placements: [{ transform: { position: [0.58, 0.92, 0.64] } }],
          },
        },
      },
    ],
  },
});
