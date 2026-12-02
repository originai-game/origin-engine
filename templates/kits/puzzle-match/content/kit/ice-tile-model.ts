import { file } from "@origingame/engine/author";

// Glacial frosted tile plate sitting on top of a board socket until cracked by a match.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "frostCore",
        input: {
          kind: "material",
          desc: {
            color: [0.64, 0.90, 1.0],
            emissive: [0.22, 0.62, 0.88],
            emissiveIntensity: 0.75,
            roughness: 0.16,
            metalness: 0.12,
          },
        },
      },
      {
        name: "frostRim",
        input: {
          kind: "material",
          desc: {
            color: [0.88, 0.98, 1.0],
            emissive: [0.48, 0.88, 1.0],
            emissiveIntensity: 1.3,
            roughness: 0.10,
            metalness: 0.2,
          },
        },
      },
      {
        name: "plate",
        input: {
          kind: "part",
          desc: {
            material: "frostCore",
            geometry: { kind: "boxGeometry", desc: { width: 1.06, height: 0.08, depth: 1.06 } },
            placements: [{ transform: { position: [0, 0.06, 0] } }],
          },
        },
      },
      {
        name: "rimNS",
        input: {
          kind: "part",
          desc: {
            material: "frostRim",
            geometry: { kind: "boxGeometry", desc: { width: 1.08, height: 0.09, depth: 0.09 } },
            placements: [
              { transform: { position: [0, 0.10, -0.49] } },
              { transform: { position: [0, 0.10, 0.49] } },
            ],
          },
        },
      },
      {
        name: "rimWE",
        input: {
          kind: "part",
          desc: {
            material: "frostRim",
            geometry: { kind: "boxGeometry", desc: { width: 0.09, height: 0.09, depth: 0.90 } },
            placements: [
              { transform: { position: [-0.49, 0.10, 0] } },
              { transform: { position: [0.49, 0.10, 0] } },
            ],
          },
        },
      },
    ],
  },
});
