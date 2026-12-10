import { file } from "@origingame/engine/author";

// Procedural snow-dusted Arctic spruce conifer.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "trunk", input: { kind: "material", desc: { color: [0.22, 0.17, 0.14], roughness: 0.92 } } },
      { name: "needles", input: { kind: "material", desc: { color: [0.12, 0.24, 0.2], roughness: 0.85 } } },
      { name: "snow", input: { kind: "material", desc: { color: [0.82, 0.88, 0.94], roughness: 0.72 } } },
      {
        name: "stem",
        input: {
          kind: "part",
          desc: {
            material: "trunk",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.12, radiusBottom: 0.26, height: 2.2, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 1.1, 0] } }],
          },
        },
      },
      {
        name: "tierLow",
        input: {
          kind: "part",
          desc: {
            material: "needles",
            geometry: { kind: "coneGeometry", desc: { radius: 1.85, height: 2.4, radialSegments: 9 } },
            placements: [{ transform: { position: [0, 2.4, 0] } }],
          },
        },
      },
      {
        name: "tierMid",
        input: {
          kind: "part",
          desc: {
            material: "needles",
            geometry: { kind: "coneGeometry", desc: { radius: 1.38, height: 2.2, radialSegments: 9 } },
            placements: [{ transform: { position: [0, 4.0, 0] } }],
          },
        },
      },
      {
        name: "snowCap",
        input: {
          kind: "part",
          desc: {
            material: "snow",
            geometry: { kind: "coneGeometry", desc: { radius: 0.92, height: 1.9, radialSegments: 9 } },
            placements: [{ transform: { position: [0, 5.45, 0] } }],
          },
        },
      },
    ],
  },
});
