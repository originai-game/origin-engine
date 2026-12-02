import { file } from "@origingame/engine/author";

// Fast, agile amber-crimson scout runner with swept visor and streamlined silhouette.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "cloak-mat", input: { kind: "material", desc: { color: [0.95, 0.56, 0.16], roughness: 0.52 } } },
      { name: "trim-mat", input: { kind: "material", desc: { color: [0.24, 0.26, 0.32], roughness: 0.44 } } },
      { name: "visor-mat", input: { kind: "material", desc: { color: [1.0, 0.88, 0.34], roughness: 0.32 } } },

      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "trim-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.40, height: 0.24, depth: 0.36 } },
            placements: [{ transform: { position: [0, 0.12, 0] } }],
          },
        },
      },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "cloak-mat",
            geometry: { kind: "coneGeometry", desc: { radius: 0.34, height: 0.74, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.58, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "trim-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.22, widthSegments: 10, heightSegments: 8 } },
            placements: [{ transform: { position: [0, 0.96, 0] } }],
          },
        },
      },
      {
        name: "plume",
        input: {
          kind: "part",
          desc: {
            material: "visor-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.10, height: 0.14, depth: 0.42 } },
            placements: [{ transform: { position: [0, 1.08, -0.14] } }],
          },
        },
      },
    ],
  },
});
