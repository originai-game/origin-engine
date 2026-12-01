import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "flame",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.88, 0.42],
            emissive: [1.0, 0.76, 0.2],
            emissiveIntensity: 2.2,
            roughness: 0.2,
          },
        },
      },
      {
        name: "beam",
        input: {
          kind: "part",
          desc: {
            material: "flame",
            geometry: { kind: "octahedronGeometry", desc: { radius: 0.54, detail: 0 } },
            placements: [{ transform: { position: [0, 2.48, 0] } }],
          },
        },
      },
      {
        name: "spire",
        input: {
          kind: "part",
          desc: {
            material: "flame",
            geometry: { kind: "coneGeometry", desc: { radius: 0.22, height: 2.4, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 3.8, 0] } }],
          },
        },
      },
    ],
  },
});
