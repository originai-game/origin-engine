import { file } from "@origingame/engine/author";

// Radiant cyan-white torus ring showing the actively selected gem ready to swap.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "selectCyan",
        input: {
          kind: "material",
          desc: {
            color: [0.65, 0.96, 1.0],
            emissive: [0.28, 0.88, 1.0],
            emissiveIntensity: 1.8,
            roughness: 0.15,
            metalness: 0.2,
          },
        },
      },
      {
        name: "ring",
        input: {
          kind: "part",
          desc: {
            material: "selectCyan",
            geometry: { kind: "torusGeometry", desc: { radius: 0.46, tube: 0.055, radialSegments: 10, tubularSegments: 24 } },
            placements: [{ transform: { position: [0, 0.14, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
    ],
  },
});
