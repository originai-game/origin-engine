import { file } from "@origingame/engine/author";

// Procedural weeping cherry blossom (sakura) tree with dark gnarled bark and
// airy multi-tiered blossom clusters.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "bark", input: { kind: "material", desc: { color: [0.22, 0.14, 0.12], roughness: 0.9 } } },
      { name: "blossomDeep", input: { kind: "material", desc: { color: [0.95, 0.56, 0.72], emissive: [0.24, 0.08, 0.14], emissiveIntensity: 0.35, roughness: 0.78 } } },
      { name: "blossomMid", input: { kind: "material", desc: { color: [0.99, 0.72, 0.84], emissive: [0.3, 0.12, 0.19], emissiveIntensity: 0.4, roughness: 0.74 } } },
      { name: "blossomTip", input: { kind: "material", desc: { color: [1.0, 0.86, 0.92], emissive: [0.35, 0.18, 0.24], emissiveIntensity: 0.45, roughness: 0.68 } } },
      {
        name: "trunk",
        input: {
          kind: "part",
          desc: {
            material: "bark",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.16, radiusBottom: 0.34, height: 3.6, radialSegments: 10 } },
            placements: [{ transform: { position: [0, 1.8, 0] } }],
          },
        },
      },
      {
        name: "boughL",
        input: {
          kind: "part",
          desc: {
            material: "bark",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.07, radiusBottom: 0.14, height: 2.0, radialSegments: 8 } },
            placements: [{ transform: { position: [-0.75, 3.65, 0.15], quaternion: [0, 0, 0.38, 0.925] } }],
          },
        },
      },
      {
        name: "boughR",
        input: {
          kind: "part",
          desc: {
            material: "bark",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.07, radiusBottom: 0.14, height: 1.9, radialSegments: 8 } },
            placements: [{ transform: { position: [0.72, 3.55, -0.2], quaternion: [0, 0, -0.36, 0.933] } }],
          },
        },
      },
      {
        name: "canopyBase",
        input: {
          kind: "part",
          desc: {
            material: "blossomDeep",
            geometry: { kind: "icosahedronGeometry", desc: { radius: 1.15, detail: 2 } },
            placements: [
              { transform: { position: [-1.15, 4.15, 0.2], scale: [1.25, 0.62, 1.1] } },
              { transform: { position: [1.1, 4.05, -0.25], scale: [1.2, 0.6, 1.05] } },
              { transform: { position: [0.05, 4.55, -0.15], scale: [1.3, 0.68, 1.2] } },
            ],
          },
        },
      },
      {
        name: "canopyMid",
        input: {
          kind: "part",
          desc: {
            material: "blossomMid",
            geometry: { kind: "icosahedronGeometry", desc: { radius: 0.85, detail: 2 } },
            placements: [
              { transform: { position: [-1.7, 3.85, 0.55], scale: [1.15, 0.58, 1.0] } },
              { transform: { position: [1.65, 3.78, 0.35], scale: [1.1, 0.55, 1.0] } },
              { transform: { position: [-0.45, 5.15, 0.35], scale: [1.15, 0.64, 1.05] } },
              { transform: { position: [0.65, 5.05, -0.35], scale: [1.1, 0.6, 1.0] } },
            ],
          },
        },
      },
      {
        name: "canopyTip",
        input: {
          kind: "part",
          desc: {
            material: "blossomTip",
            geometry: { kind: "icosahedronGeometry", desc: { radius: 0.58, detail: 2 } },
            placements: [
              { transform: { position: [0, 5.65, 0.1], scale: [1.2, 0.6, 1.1] } },
              { transform: { position: [-1.2, 4.75, 0.75], scale: [1.0, 0.55, 0.95] } },
              { transform: { position: [1.25, 4.65, 0.55], scale: [1.0, 0.55, 0.95] } },
            ],
          },
        },
      },
    ],
  },
});
