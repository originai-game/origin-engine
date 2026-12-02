import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "deck", input: { kind: "material", desc: { color: [0.84, 0.87, 0.91], roughness: 0.85 } } },
      { name: "curb", input: { kind: "material", desc: { color: [0.95, 0.97, 0.99], roughness: 0.72 } } },
      { name: "stripe", input: { kind: "material", desc: { color: [0.52, 0.59, 0.68], roughness: 0.75 } } },
      { name: "marker", input: { kind: "material", desc: { color: [0.97, 0.98, 1.0], roughness: 0.6 } } },
      {
        name: "pylon",
        input: { kind: "material", desc: { color: [0.24, 0.34, 0.48], roughness: 0.55 } },
      },
      {
        name: "beacon",
        input: {
          kind: "material",
          desc: { color: [0.24, 0.84, 0.96], emissive: [0.10, 0.36, 0.48], roughness: 0.35 },
        },
      },
      {
        name: "roadbed",
        input: {
          kind: "part",
          desc: {
            material: "deck",
            geometry: { kind: "boxGeometry", desc: { width: 8.4, height: 0.5, depth: 20.4 } },
            placements: [{ transform: { position: [0, -0.25, -10] } }],
          },
        },
      },
      {
        name: "curbs",
        input: {
          kind: "part",
          desc: {
            material: "curb",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.68, depth: 20.4 } },
            placements: [
              { transform: { position: [-4.4, 0.04, -10] } },
              { transform: { position: [4.4, 0.04, -10] } },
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
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.03, depth: 20.2 } },
            placements: [
              { transform: { position: [-1.2, 0.01, -10] } },
              { transform: { position: [1.2, 0.01, -10] } },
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
              { transform: { position: [0, 0.012, -5] } },
              { transform: { position: [0, 0.012, -10] } },
              { transform: { position: [0, 0.012, -15] } },
              { transform: { position: [0, 0.012, -20] } },
            ],
          },
        },
      },
      {
        name: "side-pylons",
        input: {
          kind: "part",
          desc: {
            material: "pylon",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 1.9, depth: 0.24 } },
            placements: [
              { transform: { position: [-4.72, 0.95, -5] } },
              { transform: { position: [4.72, 0.95, -5] } },
              { transform: { position: [-4.72, 0.95, -15] } },
              { transform: { position: [4.72, 0.95, -15] } },
            ],
          },
        },
      },
      {
        name: "pylon-beacons",
        input: {
          kind: "part",
          desc: {
            material: "beacon",
            geometry: { kind: "boxGeometry", desc: { width: 0.28, height: 0.18, depth: 0.28 } },
            placements: [
              { transform: { position: [-4.72, 1.94, -5] } },
              { transform: { position: [4.72, 1.94, -5] } },
              { transform: { position: [-4.72, 1.94, -15] } },
              { transform: { position: [4.72, 1.94, -15] } },
            ],
          },
        },
      },
    ],
  },
});
