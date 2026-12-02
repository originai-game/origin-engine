import { file } from "@origingame/engine/author";

// Prismatic triple-band halo + star crown marking a Match-5 Color-Bomb gem.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "prismCyan",
        input: {
          kind: "material",
          desc: {
            color: [0.45, 0.98, 1.0],
            emissive: [0.18, 0.90, 1.0],
            emissiveIntensity: 2.4,
            roughness: 0.08,
            metalness: 0.5,
          },
        },
      },
      {
        name: "prismMagenta",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.42, 0.94],
            emissive: [0.98, 0.24, 0.88],
            emissiveIntensity: 2.3,
            roughness: 0.08,
            metalness: 0.5,
          },
        },
      },
      {
        name: "prismGold",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.98, 0.86],
            emissive: [1.0, 0.92, 0.55],
            emissiveIntensity: 2.6,
            roughness: 0.06,
            metalness: 0.6,
          },
        },
      },
      {
        name: "ringA",
        input: {
          kind: "part",
          desc: {
            material: "prismCyan",
            geometry: { kind: "torusGeometry", desc: { radius: 0.48, tube: 0.045, radialSegments: 8, tubularSegments: 22 } },
            placements: [{ transform: { position: [0, 0.05, 0], quaternion: [0.653281, 0.270598, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "ringB",
        input: {
          kind: "part",
          desc: {
            material: "prismMagenta",
            geometry: { kind: "torusGeometry", desc: { radius: 0.48, tube: 0.045, radialSegments: 8, tubularSegments: 22 } },
            placements: [{ transform: { position: [0, 0.05, 0], quaternion: [0.653281, -0.270598, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "crown",
        input: {
          kind: "part",
          desc: {
            material: "prismGold",
            geometry: { kind: "octahedronGeometry", desc: { radius: 0.16, detail: 0 } },
            placements: [{ transform: { position: [0, 0.52, 0] } }],
          },
        },
      },
    ],
  },
});
