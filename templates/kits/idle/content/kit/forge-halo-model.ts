import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "brass", input: { kind: "material", desc: { color: [0.92, 0.74, 0.34], roughness: 0.28, metalness: 0.85 } } },
      { name: "node", input: { kind: "material", desc: { color: [0.24, 0.92, 1.0], emissive: [0.18, 0.86, 1.0], emissiveIntensity: 2.0, roughness: 0.16 } } },
      {
        name: "gyro-ring",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "torusGeometry", desc: { radius: 1.12, tube: 0.065, radialSegments: 8, tubularSegments: 24 } },
            placements: [{ transform: { quaternion: [0.587785, 0, 0, 0.809017] } }],
          },
        },
      },
      {
        name: "gyro-nodes",
        input: {
          kind: "part",
          desc: {
            material: "node",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.13, widthSegments: 10, heightSegments: 8 } },
            placements: [
              { transform: { position: [1.12, 0, 0] } },
              { transform: { position: [-1.12, 0, 0] } },
              { transform: { position: [0, 0.91, 0.66] } },
              { transform: { position: [0, -0.91, -0.66] } },
            ],
          },
        },
      },
    ],
  },
});
