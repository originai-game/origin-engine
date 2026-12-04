import { file } from "@origingame/engine/author";

// The village ground: a meadow out to the hills and a cobbled square under the
// buildings (content/kit/stage.ts places them on it).
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "meadow", input: { kind: "material", desc: { color: [0.36, 0.5, 0.24], roughness: 0.95 } } },
      { name: "cobble", input: { kind: "material", desc: { color: [0.56, 0.5, 0.42], roughness: 0.9 } } },
      { name: "path", input: { kind: "material", desc: { color: [0.5, 0.4, 0.28], roughness: 0.96 } } },
      {
        name: "ground",
        input: {
          kind: "part",
          desc: {
            material: "meadow",
            geometry: { kind: "boxGeometry", desc: { width: 120, height: 0.3, depth: 120 } },
            placements: [{ transform: { position: [0, -0.15, 0] } }],
          },
        },
      },
      {
        name: "square",
        input: {
          kind: "part",
          desc: {
            material: "cobble",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 9.5, radiusBottom: 9.5, height: 0.06, radialSegments: 48 } },
            placements: [{ transform: { position: [0, 0.03, -1.5] } }],
          },
        },
      },
      {
        name: "road",
        input: {
          kind: "part",
          desc: {
            material: "path",
            geometry: { kind: "boxGeometry", desc: { width: 3.6, height: 0.04, depth: 40 } },
            placements: [{ transform: { position: [0, 0.02, 18] } }, { transform: { position: [0, 0.02, -26] } }],
          },
        },
      },
    ],
  },
});
