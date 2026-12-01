import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "masonry", input: { kind: "material", desc: { color: [0.76, 0.74, 0.68], roughness: 0.82 } } },
      { name: "roof", input: { kind: "material", desc: { color: [0.16, 0.56, 0.78], roughness: 0.42, metalness: 0.35 } } },
      { name: "timber", input: { kind: "material", desc: { color: [0.44, 0.30, 0.20], roughness: 0.75 } } },
      {
        name: "tower",
        input: {
          kind: "part",
          desc: {
            material: "masonry",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.44, radiusBottom: 0.68, height: 1.95, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.98, 0] } }],
          },
        },
      },
      {
        name: "cap",
        input: {
          kind: "part",
          desc: {
            material: "roof",
            geometry: { kind: "coneGeometry", desc: { radius: 0.58, height: 0.62, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 2.25, 0] } }],
          },
        },
      },
      {
        name: "nacelle",
        input: {
          kind: "part",
          desc: {
            material: "timber",
            geometry: { kind: "boxGeometry", desc: { width: 0.38, height: 0.36, depth: 0.92 } },
            placements: [{ transform: { position: [0, 1.82, 0.2] } }],
          },
        },
      },
    ],
  },
});
