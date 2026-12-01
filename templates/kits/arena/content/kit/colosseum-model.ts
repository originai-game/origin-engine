import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "sand", input: { kind: "material", desc: { color: [0.76, 0.66, 0.5], roughness: 0.92 } } },
      { name: "inlay", input: { kind: "material", desc: { color: [0.62, 0.44, 0.3], roughness: 0.82 } } },
      { name: "stone", input: { kind: "material", desc: { color: [0.68, 0.64, 0.58], roughness: 0.85 } } },
      { name: "bevel-stone", input: { kind: "material", desc: { color: [0.78, 0.74, 0.66], roughness: 0.75 } } },
      { name: "bronze", input: { kind: "material", desc: { color: [0.76, 0.56, 0.24], roughness: 0.4, metalness: 0.55 } } },
      {
        name: "floor",
        input: {
          kind: "part",
          desc: {
            material: "sand",
            geometry: { kind: "boxGeometry", desc: { width: 20, height: 0.3, depth: 16 } },
            placements: [{ transform: { position: [0, -0.15, 0] } }],
          },
        },
      },
      {
        name: "center-ring",
        input: {
          kind: "part",
          desc: {
            material: "inlay",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 3.1, radiusBottom: 3.2, height: 0.04 } },
            placements: [{ transform: { position: [0, 0.02, 0] } }],
          },
        },
      },
      {
        name: "center-disc",
        input: {
          kind: "part",
          desc: {
            material: "sand",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 2.55, radiusBottom: 2.55, height: 0.05 } },
            placements: [{ transform: { position: [0, 0.025, 0] } }],
          },
        },
      },
      {
        name: "center-seal",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.65, radiusBottom: 0.72, height: 0.06 } },
            placements: [{ transform: { position: [0, 0.03, 0] } }],
          },
        },
      },
      // Perimeter colosseum walls (north, south, west, east) with stepped beveled coping ledges.
      {
        name: "wall-ns-base",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "boxGeometry", desc: { width: 20.6, height: 1.5, depth: 0.6 } },
            placements: [
              { transform: { position: [0, 0.75, -8.1] } },
              { transform: { position: [0, 0.75, 8.1] } },
            ],
          },
        },
      },
      {
        name: "wall-ns-bevel",
        input: {
          kind: "part",
          desc: {
            material: "bevel-stone",
            geometry: { kind: "boxGeometry", desc: { width: 20.2, height: 0.24, depth: 0.85 } },
            placements: [
              { transform: { position: [0, 1.58, -8.1] } },
              { transform: { position: [0, 1.58, 8.1] } },
            ],
          },
        },
      },
      {
        name: "wall-ew-base",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "boxGeometry", desc: { width: 0.6, height: 1.5, depth: 16.6 } },
            placements: [
              { transform: { position: [-10.1, 0.75, 0] } },
              { transform: { position: [10.1, 0.75, 0] } },
            ],
          },
        },
      },
      {
        name: "wall-ew-bevel",
        input: {
          kind: "part",
          desc: {
            material: "bevel-stone",
            geometry: { kind: "boxGeometry", desc: { width: 0.85, height: 0.24, depth: 16.2 } },
            placements: [
              { transform: { position: [-10.1, 1.58, 0] } },
              { transform: { position: [10.1, 1.58, 0] } },
            ],
          },
        },
      },
      // Beveled 45-degree corner buttresses and gilded finials.
      {
        name: "corner-bevels",
        input: {
          kind: "part",
          desc: {
            material: "bevel-stone",
            geometry: { kind: "boxGeometry", desc: { width: 2.2, height: 1.85, depth: 0.75 } },
            placements: [
              { transform: { position: [-9.2, 0.925, -7.2], quaternion: [0, 0.382683, 0, 0.92388] } },
              { transform: { position: [9.2, 0.925, -7.2], quaternion: [0, -0.382683, 0, 0.92388] } },
              { transform: { position: [-9.2, 0.925, 7.2], quaternion: [0, -0.382683, 0, 0.92388] } },
              { transform: { position: [9.2, 0.925, 7.2], quaternion: [0, 0.382683, 0, 0.92388] } },
            ],
          },
        },
      },
      {
        name: "corner-finials",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.32 } },
            placements: [
              { transform: { position: [-9.2, 2.08, -7.2] } },
              { transform: { position: [9.2, 2.08, -7.2] } },
              { transform: { position: [-9.2, 2.08, 7.2] } },
              { transform: { position: [9.2, 2.08, 7.2] } },
            ],
          },
        },
      },
    ],
  },
});
