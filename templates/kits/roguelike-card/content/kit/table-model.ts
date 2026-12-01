import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "mahogany", input: { kind: "material", desc: { color: [0.22, 0.14, 0.1], roughness: 0.72 } } },
      { name: "brass", input: { kind: "material", desc: { color: [0.82, 0.66, 0.28], roughness: 0.32, metalness: 0.75 } } },
      { name: "slate", input: { kind: "material", desc: { color: [0.16, 0.19, 0.25], roughness: 0.86 } } },
      { name: "plinth", input: { kind: "material", desc: { color: [0.26, 0.28, 0.34], roughness: 0.78 } } },
      { name: "heroPad", input: { kind: "material", desc: { color: [0.15, 0.44, 0.72], roughness: 0.55 } } },
      { name: "enemyPad", input: { kind: "material", desc: { color: [0.72, 0.2, 0.22], roughness: 0.55 } } },
      { name: "ember", input: { kind: "material", desc: { color: [1.0, 0.62, 0.18], roughness: 0.25 } } },
      {
        name: "table-base",
        input: {
          kind: "part",
          desc: {
            material: "mahogany",
            geometry: { kind: "boxGeometry", desc: { width: 12.6, height: 0.55, depth: 7.4 } },
            placements: [{ transform: { position: [0, -0.35, 0] } }],
          },
        },
      },
      {
        name: "table-felt",
        input: {
          kind: "part",
          desc: {
            material: "slate",
            geometry: { kind: "boxGeometry", desc: { width: 11.4, height: 0.12, depth: 6.2 } },
            placements: [{ transform: { position: [0, -0.02, 0] } }],
          },
        },
      },
      {
        name: "rim-ns",
        input: {
          kind: "part",
          desc: {
            material: "mahogany",
            geometry: { kind: "boxGeometry", desc: { width: 12.6, height: 0.32, depth: 0.52 } },
            placements: [
              { transform: { position: [0, 0.08, -3.44] } },
              { transform: { position: [0, 0.08, 3.44] } },
            ],
          },
        },
      },
      {
        name: "rim-ew",
        input: {
          kind: "part",
          desc: {
            material: "mahogany",
            geometry: { kind: "boxGeometry", desc: { width: 0.52, height: 0.32, depth: 7.4 } },
            placements: [
              { transform: { position: [-6.04, 0.08, 0] } },
              { transform: { position: [6.04, 0.08, 0] } },
            ],
          },
        },
      },
      {
        name: "plinth-lower",
        input: {
          kind: "part",
          desc: {
            material: "plinth",
            geometry: { kind: "boxGeometry", desc: { width: 8.6, height: 0.2, depth: 4.2 } },
            placements: [{ transform: { position: [0, 0.12, 0] } }],
          },
        },
      },
      {
        name: "plinth-upper",
        input: {
          kind: "part",
          desc: {
            material: "slate",
            geometry: { kind: "boxGeometry", desc: { width: 8.1, height: 0.12, depth: 3.7 } },
            placements: [{ transform: { position: [0, 0.28, 0] } }],
          },
        },
      },
      {
        name: "center-inlay",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 0.04, depth: 3.5 } },
            placements: [{ transform: { position: [0, 0.35, 0] } }],
          },
        },
      },
      {
        name: "hero-pedestal",
        input: {
          kind: "part",
          desc: {
            material: "heroPad",
            geometry: { kind: "boxGeometry", desc: { width: 2.1, height: 0.08, depth: 2.1 } },
            placements: [{ transform: { position: [-2.35, 0.36, 0] } }],
          },
        },
      },
      {
        name: "enemy-pedestal",
        input: {
          kind: "part",
          desc: {
            material: "enemyPad",
            geometry: { kind: "boxGeometry", desc: { width: 2.2, height: 0.08, depth: 2.2 } },
            placements: [{ transform: { position: [2.35, 0.36, 0] } }],
          },
        },
      },
      {
        name: "brazier-posts",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.9, depth: 0.42 } },
            placements: [
              { transform: { position: [-4.95, 0.48, -2.35] } },
              { transform: { position: [4.95, 0.48, -2.35] } },
              { transform: { position: [-4.95, 0.48, 2.35] } },
              { transform: { position: [4.95, 0.48, 2.35] } },
            ],
          },
        },
      },
      {
        name: "brazier-flames",
        input: {
          kind: "part",
          desc: {
            material: "ember",
            geometry: { kind: "boxGeometry", desc: { width: 0.28, height: 0.26, depth: 0.28 } },
            placements: [
              { transform: { position: [-4.95, 1.06, -2.35] } },
              { transform: { position: [4.95, 1.06, -2.35] } },
              { transform: { position: [-4.95, 1.06, 2.35] } },
              { transform: { position: [4.95, 1.06, 2.35] } },
            ],
          },
        },
      },
    ],
  },
});
