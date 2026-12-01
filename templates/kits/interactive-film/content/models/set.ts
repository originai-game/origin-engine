import { file } from "@origingame/engine/author";

// White-box lantern courtyard set for 3D and 2.5D live segments.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "floor", input: { kind: "material", desc: { color: [0.09, 0.09, 0.11], roughness: 0.88 } } },
      { name: "dais", input: { kind: "material", desc: { color: [0.16, 0.15, 0.17], roughness: 0.78 } } },
      { name: "stone", input: { kind: "material", desc: { color: [0.34, 0.31, 0.28], roughness: 0.72 } } },
      { name: "brass", input: { kind: "material", desc: { color: [0.76, 0.58, 0.28], metalness: 0.75, roughness: 0.32 } } },
      { name: "cloak", input: { kind: "material", desc: { color: [0.12, 0.14, 0.2], roughness: 0.85 } } },
      { name: "scarf", input: { kind: "material", desc: { color: [0.68, 0.24, 0.18], roughness: 0.65 } } },
      {
        name: "floor",
        input: {
          kind: "part",
          desc: {
            material: "floor",
            placements: [{ transform: { position: [0, -0.06, 0] } }],
            geometry: { kind: "boxGeometry", desc: { width: 16, height: 0.12, depth: 16 } },
          },
        },
      },
      {
        name: "dais",
        input: {
          kind: "part",
          desc: {
            material: "dais",
            placements: [{ transform: { position: [0, 0.08, 0] } }],
            geometry: { kind: "boxGeometry", desc: { width: 5.4, height: 0.16, depth: 4.2 } },
          },
        },
      },
      {
        name: "arch-left",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [-2.1, 1.7, -1.6] } }],
            geometry: { kind: "boxGeometry", desc: { width: 0.72, height: 3.4, depth: 0.72 } },
          },
        },
      },
      {
        name: "arch-right",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [2.1, 1.7, -1.6] } }],
            geometry: { kind: "boxGeometry", desc: { width: 0.72, height: 3.4, depth: 0.72 } },
          },
        },
      },
      {
        name: "arch-lintel",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [0, 3.52, -1.6] } }],
            geometry: { kind: "boxGeometry", desc: { width: 5.4, height: 0.48, depth: 0.9 } },
          },
        },
      },
      {
        name: "back-pillar-left",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [-3.8, 1.15, -3.6] } }],
            geometry: { kind: "boxGeometry", desc: { width: 0.65, height: 2.3, depth: 0.65 } },
          },
        },
      },
      {
        name: "back-pillar-right",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [3.8, 1.15, -3.6] } }],
            geometry: { kind: "boxGeometry", desc: { width: 0.65, height: 2.3, depth: 0.65 } },
          },
        },
      },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [0.6, 0.56, 0.2] } }],
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.48, radiusBottom: 0.62, height: 0.8 } },
          },
        },
      },
      {
        name: "lantern-base",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            placements: [{ transform: { position: [0.6, 1.0, 0.2] } }],
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.3, radiusBottom: 0.36, height: 0.1 } },
          },
        },
      },
      {
        name: "lantern-cap",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            placements: [{ transform: { position: [0.6, 1.62, 0.2] } }],
            geometry: { kind: "coneGeometry", desc: { radius: 0.34, height: 0.24, radialSegments: 8 } },
          },
        },
      },
      {
        name: "watcher-body",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            placements: [{ transform: { position: [-1.15, 0.92, -0.35] } }],
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.24, radiusBottom: 0.42, height: 1.52 } },
          },
        },
      },
      {
        name: "watcher-collar",
        input: {
          kind: "part",
          desc: {
            material: "scarf",
            placements: [{ transform: { position: [-1.15, 1.64, -0.35] } }],
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.28, radiusBottom: 0.26, height: 0.16 } },
          },
        },
      },
      {
        name: "watcher-head",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            placements: [{ transform: { position: [-1.15, 1.88, -0.35] } }],
            geometry: { kind: "sphereGeometry", desc: { radius: 0.2 } },
          },
        },
      },
    ],
  },
});
