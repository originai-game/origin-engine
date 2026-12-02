import { file } from "@origingame/engine/author";

// Fiery ember-orange blast ring + 4 radial spikes marking an L/T-match 3x3 Bomb gem.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "bombFlame",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.48, 0.14],
            emissive: [1.0, 0.34, 0.06],
            emissiveIntensity: 2.3,
            roughness: 0.14,
            metalness: 0.3,
          },
        },
      },
      {
        name: "bombCore",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.90, 0.54],
            emissive: [1.0, 0.72, 0.20],
            emissiveIntensity: 2.0,
            roughness: 0.12,
            metalness: 0.4,
          },
        },
      },
      {
        name: "outerRing",
        input: {
          kind: "part",
          desc: {
            material: "bombFlame",
            geometry: { kind: "torusGeometry", desc: { radius: 0.48, tube: 0.055, radialSegments: 8, tubularSegments: 20 } },
            placements: [{ transform: { position: [0, 0.02, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "spikes",
        input: {
          kind: "part",
          desc: {
            material: "bombCore",
            geometry: { kind: "coneGeometry", desc: { radius: 0.11, height: 0.24, radialSegments: 4 } },
            placements: [
              { transform: { position: [0.40, 0.06, 0.40], quaternion: [0.353553, -0.353553, -0.353553, 0.788675] } },
              { transform: { position: [-0.40, 0.06, 0.40], quaternion: [0.353553, 0.353553, 0.353553, 0.788675] } },
              { transform: { position: [0.40, 0.06, -0.40], quaternion: [-0.353553, 0.353553, -0.353553, 0.788675] } },
              { transform: { position: [-0.40, 0.06, -0.40], quaternion: [-0.353553, -0.353553, 0.353553, 0.788675] } },
            ],
          },
        },
      },
    ],
  },
});
