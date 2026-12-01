import { file } from "@origingame/engine/author";

// Glowing golden 4-side cursor bracket resting on the stone board tile.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "cursorGold",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.88, 0.32],
            emissive: [1.0, 0.78, 0.18],
            emissiveIntensity: 1.45,
            roughness: 0.25,
            metalness: 0.5,
          },
        },
      },
      {
        name: "barNS",
        input: {
          kind: "part",
          desc: {
            material: "cursorGold",
            geometry: { kind: "boxGeometry", desc: { width: 1.12, height: 0.08, depth: 0.09 } },
            placements: [
              { transform: { position: [0, 0.09, -0.52] } },
              { transform: { position: [0, 0.09, 0.52] } },
            ],
          },
        },
      },
      {
        name: "barWE",
        input: {
          kind: "part",
          desc: {
            material: "cursorGold",
            geometry: { kind: "boxGeometry", desc: { width: 0.09, height: 0.08, depth: 1.12 } },
            placements: [
              { transform: { position: [-0.52, 0.09, 0] } },
              { transform: { position: [0.52, 0.09, 0] } },
            ],
          },
        },
      },
    ],
  },
});
