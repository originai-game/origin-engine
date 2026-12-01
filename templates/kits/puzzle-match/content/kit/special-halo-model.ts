import { file } from "@origingame/engine/author";

// Radiant white-gold directional band marking a Match-4+ Line-Clear special gem.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "halo",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.97, 0.82],
            emissive: [1.0, 0.88, 0.42],
            emissiveIntensity: 2.1,
            roughness: 0.1,
            metalness: 0.4,
          },
        },
      },
      {
        name: "ring",
        input: {
          kind: "part",
          desc: {
            material: "halo",
            geometry: { kind: "torusGeometry", desc: { radius: 0.46, tube: 0.045, radialSegments: 8, tubularSegments: 20 } },
            placements: [{ transform: { position: [0, 0.02, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "arrowLeft",
        input: {
          kind: "part",
          desc: {
            material: "halo",
            geometry: { kind: "coneGeometry", desc: { radius: 0.12, height: 0.22, radialSegments: 4 } },
            placements: [{ transform: { position: [-0.52, 0.02, 0], quaternion: [0, 0, 0.707107, 0.707107] } }],
          },
        },
      },
      {
        name: "arrowRight",
        input: {
          kind: "part",
          desc: {
            material: "halo",
            geometry: { kind: "coneGeometry", desc: { radius: 0.12, height: 0.22, radialSegments: 4 } },
            placements: [{ transform: { position: [0.52, 0.02, 0], quaternion: [0, 0, -0.707107, 0.707107] } }],
          },
        },
      },
    ],
  },
});
