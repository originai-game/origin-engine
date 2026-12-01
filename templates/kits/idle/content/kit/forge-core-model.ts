import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "crystal", input: { kind: "material", desc: { color: [1.0, 0.80, 0.26], emissive: [1.0, 0.64, 0.14], emissiveIntensity: 2.2, roughness: 0.14, metalness: 0.1 } } },
      { name: "crown", input: { kind: "material", desc: { color: [1.0, 0.95, 0.74], emissive: [1.0, 0.86, 0.45], emissiveIntensity: 1.8, roughness: 0.1 } } },
      {
        name: "upper-spire",
        input: {
          kind: "part",
          desc: {
            material: "crystal",
            geometry: { kind: "coneGeometry", desc: { radius: 0.56, height: 0.95, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.47, 0] } }],
          },
        },
      },
      {
        name: "lower-spire",
        input: {
          kind: "part",
          desc: {
            material: "crystal",
            geometry: { kind: "coneGeometry", desc: { radius: 0.56, height: 0.75, radialSegments: 6 } },
            placements: [{ transform: { position: [0, -0.37, 0], quaternion: [1, 0, 0, 0] } }],
          },
        },
      },
      {
        name: "heart",
        input: {
          kind: "part",
          desc: {
            material: "crown",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.24, widthSegments: 10, heightSegments: 8 } },
            placements: [{ transform: { position: [0, 0.05, 0] } }],
          },
        },
      },
    ],
  },
});
