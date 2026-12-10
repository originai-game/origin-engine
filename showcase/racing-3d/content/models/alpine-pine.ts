import { file } from "@origingame/engine/author";

// Multi-tiered alpine conifer pine built with the procedural geometry pipeline.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "bark", input: { kind: "material", desc: { color: [0.22, 0.14, 0.08], roughness: 0.94, metalness: 0.0 } } },
      { name: "needlesDeep", input: { kind: "material", desc: { color: [0.07, 0.19, 0.09], roughness: 0.86, metalness: 0.0 } } },
      { name: "needlesMid", input: { kind: "material", desc: { color: [0.1, 0.25, 0.11], roughness: 0.84, metalness: 0.0 } } },
      { name: "needlesTop", input: { kind: "material", desc: { color: [0.14, 0.31, 0.13], roughness: 0.82, metalness: 0.0 } } },
      {
        name: "trunk",
        input: {
          kind: "part",
          desc: {
            material: "bark",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.12, radiusBottom: 0.24, height: 2.6, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 1.3, 0] } }],
          },
        },
      },
      {
        name: "tier1",
        input: {
          kind: "part",
          desc: {
            material: "needlesDeep",
            geometry: { kind: "coneGeometry", desc: { radius: 2.1, height: 2.8, radialSegments: 9 } },
            placements: [{ transform: { position: [0, 2.7, 0] } }],
          },
        },
      },
      {
        name: "tier2",
        input: {
          kind: "part",
          desc: {
            material: "needlesMid",
            geometry: { kind: "coneGeometry", desc: { radius: 1.65, height: 2.6, radialSegments: 9 } },
            placements: [{ transform: { position: [0, 4.3, 0] } }],
          },
        },
      },
      {
        name: "tier3",
        input: {
          kind: "part",
          desc: {
            material: "needlesTop",
            geometry: { kind: "coneGeometry", desc: { radius: 1.1, height: 2.4, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 5.8, 0] } }],
          },
        },
      },
    ],
  },
});
