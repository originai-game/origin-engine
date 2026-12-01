import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "deck", input: { kind: "material", desc: { color: [0.84, 0.87, 0.90], roughness: 0.85 } } },
      { name: "curb", input: { kind: "material", desc: { color: [0.95, 0.96, 0.98], roughness: 0.72 } } },
      { name: "stripe", input: { kind: "material", desc: { color: [0.58, 0.64, 0.72], roughness: 0.75 } } },
      { name: "marker", input: { kind: "material", desc: { color: [0.96, 0.97, 0.99], roughness: 0.65 } } },
      {
        name: "roadbed",
        input: {
          kind: "part",
          desc: {
            material: "deck",
            geometry: { kind: "boxGeometry", desc: { width: 8.4, height: 0.5, depth: 84 } },
            placements: [{ transform: { position: [0, -0.25, -36] } }],
          },
        },
      },
      {
        name: "curbs",
        input: {
          kind: "part",
          desc: {
            material: "curb",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.68, depth: 84 } },
            placements: [
              { transform: { position: [-4.4, 0.04, -36] } },
              { transform: { position: [4.4, 0.04, -36] } },
            ],
          },
        },
      },
      {
        name: "lane-lines",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.03, depth: 82 } },
            placements: [
              { transform: { position: [-1.2, 0.01, -36] } },
              { transform: { position: [1.2, 0.01, -36] } },
            ],
          },
        },
      },
      {
        name: "distance-bars",
        input: {
          kind: "part",
          desc: {
            material: "marker",
            geometry: { kind: "boxGeometry", desc: { width: 7.8, height: 0.025, depth: 0.24 } },
            placements: [
              { transform: { position: [0, 0.012, -10] } },
              { transform: { position: [0, 0.012, -20] } },
              { transform: { position: [0, 0.012, -30] } },
              { transform: { position: [0, 0.012, -40] } },
              { transform: { position: [0, 0.012, -50] } },
              { transform: { position: [0, 0.012, -60] } },
            ],
          },
        },
      },
    ],
  },
});
