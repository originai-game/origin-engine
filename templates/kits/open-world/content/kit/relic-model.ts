import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "gold",
        input: {
          kind: "material",
          desc: {
            color: [0.98, 0.78, 0.26],
            emissive: [0.92, 0.58, 0.14],
            emissiveIntensity: 1.2,
            roughness: 0.28,
            metalness: 0.5,
          },
        },
      },
      {
        name: "ring",
        input: {
          kind: "material",
          desc: {
            color: [0.58, 0.44, 0.96],
            emissive: [0.42, 0.28, 0.88],
            emissiveIntensity: 0.85,
            roughness: 0.35,
          },
        },
      },
      {
        name: "gem",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "octahedronGeometry", desc: { radius: 0.36, detail: 0 } },
            placements: [{ transform: { position: [0, 0.42, 0] } }],
          },
        },
      },
      {
        name: "halo",
        input: {
          kind: "part",
          desc: {
            material: "ring",
            geometry: { kind: "torusGeometry", desc: { radius: 0.52, tube: 0.06, radialSegments: 8, tubularSegments: 16 } },
            placements: [{ transform: { position: [0, 0.42, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
    ],
  },
});
