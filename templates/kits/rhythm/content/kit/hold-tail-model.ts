import { file } from "@origingame/engine/author";

// Unit-depth (depth = 1) glowing sustain ribbon stretched along Z by Transform.scale.z.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "tail-edge",
        input: {
          kind: "material",
          desc: {
            color: [0.16, 0.86, 0.94],
            emissive: [0.12, 0.72, 0.88],
            emissiveIntensity: 1.35,
            roughness: 0.18,
          },
        },
      },
      {
        name: "tail-core",
        input: {
          kind: "material",
          desc: {
            color: [0.96, 0.98, 1.0],
            emissive: [0.82, 0.96, 1.0],
            emissiveIntensity: 2.0,
            roughness: 0.1,
          },
        },
      },
      {
        name: "ribbon",
        input: {
          kind: "part",
          desc: {
            material: "tail-edge",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.12, depth: 1.0 } },
            placements: [{ transform: { position: [0, 0.1, 0] } }],
          },
        },
      },
      {
        name: "core",
        input: {
          kind: "part",
          desc: {
            material: "tail-core",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 0.16, depth: 1.0 } },
            placements: [{ transform: { position: [0, 0.13, 0] } }],
          },
        },
      },
    ],
  },
});
