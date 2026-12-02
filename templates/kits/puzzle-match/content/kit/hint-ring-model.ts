import { file } from "@origingame/engine/author";

// Soft luminous emerald-gold torus ring pulsing around suggested idle-hint gems.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "hintGlow",
        input: {
          kind: "material",
          desc: {
            color: [0.52, 1.0, 0.76],
            emissive: [0.22, 0.95, 0.62],
            emissiveIntensity: 1.7,
            roughness: 0.18,
            metalness: 0.15,
          },
        },
      },
      {
        name: "ring",
        input: {
          kind: "part",
          desc: {
            material: "hintGlow",
            geometry: { kind: "torusGeometry", desc: { radius: 0.44, tube: 0.04, radialSegments: 8, tubularSegments: 20 } },
            placements: [{ transform: { position: [0, 0.11, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
    ],
  },
});
