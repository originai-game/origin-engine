import { file } from "@origingame/engine/author";

// Sunlit beveled white-box fortress plateau with cobblestone S-curve lane,
// West Raider Gate, corner ramparts, and outer tabletop trees.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "meadow-mat", input: { kind: "material", desc: { color: [0.43, 0.64, 0.37], roughness: 0.88 } } },
      { name: "meadow-hi-mat", input: { kind: "material", desc: { color: [0.49, 0.70, 0.41], roughness: 0.9 } } },
      { name: "cliff-mat", input: { kind: "material", desc: { color: [0.55, 0.57, 0.61], roughness: 0.85 } } },
      { name: "wall-mat", input: { kind: "material", desc: { color: [0.76, 0.75, 0.71], roughness: 0.78 } } },
      { name: "wall-cap-mat", input: { kind: "material", desc: { color: [0.85, 0.83, 0.78], roughness: 0.72 } } },
      { name: "road-mat", input: { kind: "material", desc: { color: [0.81, 0.76, 0.65], roughness: 0.84 } } },
      { name: "curb-mat", input: { kind: "material", desc: { color: [0.60, 0.57, 0.52], roughness: 0.8 } } },
      { name: "gate-iron-mat", input: { kind: "material", desc: { color: [0.24, 0.25, 0.30], roughness: 0.48 } } },
      { name: "gate-red-mat", input: { kind: "material", desc: { color: [0.88, 0.22, 0.20], roughness: 0.55 } } },
      { name: "trunk-mat", input: { kind: "material", desc: { color: [0.45, 0.31, 0.20], roughness: 0.9 } } },
      { name: "foliage-mat", input: { kind: "material", desc: { color: [0.24, 0.48, 0.25], roughness: 0.85 } } },

      // Beveled cliff plinth under the meadow plateau.
      {
        name: "cliff-base",
        input: {
          kind: "part",
          desc: {
            material: "cliff-mat",
            geometry: { kind: "boxGeometry", desc: { width: 25.0, height: 1.4, depth: 14.4 } },
            placements: [{ transform: { position: [0, -0.82, 0] } }],
          },
        },
      },
      // Sunlit grass courtyard deck.
      {
        name: "meadow",
        input: {
          kind: "part",
          desc: {
            material: "meadow-mat",
            geometry: { kind: "boxGeometry", desc: { width: 23.6, height: 0.24, depth: 13.0 } },
            placements: [{ transform: { position: [0, -0.12, 0] } }],
          },
        },
      },
      // Subtle center meadow inlay for visual rhythm.
      {
        name: "meadow-inlay",
        input: {
          kind: "part",
          desc: {
            material: "meadow-hi-mat",
            geometry: { kind: "boxGeometry", desc: { width: 4.8, height: 0.03, depth: 5.0 } },
            placements: [{ transform: { position: [0, 0.01, -0.2] } }],
          },
        },
      },

      // Cobblestone S-curve road segments (width 1.85m, raised 0.06m above grass).
      // 1. Northwest entry straight: x in [-10.0..-2.575], z = -3.5
      {
        name: "road-nw",
        input: {
          kind: "part",
          desc: {
            material: "road-mat",
            geometry: { kind: "boxGeometry", desc: { width: 7.45, height: 0.08, depth: 1.85 } },
            placements: [{ transform: { position: [-6.3, 0.04, -3.5] } }],
          },
        },
      },
      // 2. West vertical drop: x = -3.5, z in [-4.425..4.425]
      {
        name: "road-w",
        input: {
          kind: "part",
          desc: {
            material: "road-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.85, height: 0.08, depth: 8.85 } },
            placements: [{ transform: { position: [-3.5, 0.04, 0.0] } }],
          },
        },
      },
      // 3. South central straight: x in [-4.425..4.425], z = 3.5
      {
        name: "road-s",
        input: {
          kind: "part",
          desc: {
            material: "road-mat",
            geometry: { kind: "boxGeometry", desc: { width: 8.85, height: 0.08, depth: 1.85 } },
            placements: [{ transform: { position: [0.0, 0.04, 3.5] } }],
          },
        },
      },
      // 4. East vertical climb: x = 3.5, z in [-4.425..4.425]
      {
        name: "road-e",
        input: {
          kind: "part",
          desc: {
            material: "road-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.85, height: 0.08, depth: 8.85 } },
            placements: [{ transform: { position: [3.5, 0.04, 0.0] } }],
          },
        },
      },
      // 5. Northeast exit straight to Keep: x in [2.575..10.0], z = -3.5
      {
        name: "road-ne",
        input: {
          kind: "part",
          desc: {
            material: "road-mat",
            geometry: { kind: "boxGeometry", desc: { width: 7.45, height: 0.08, depth: 1.85 } },
            placements: [{ transform: { position: [6.3, 0.04, -3.5] } }],
          },
        },
      },

      // Stone curb edgings framing the lane cleanly.
      {
        name: "curbs-h-short",
        input: {
          kind: "part",
          desc: {
            material: "curb-mat",
            geometry: { kind: "boxGeometry", desc: { width: 7.45, height: 0.12, depth: 0.18 } },
            placements: [
              { transform: { position: [-6.3, 0.06, -4.5] } },
              { transform: { position: [-6.75, 0.06, -2.5] } },
              { transform: { position: [6.3, 0.06, -4.5] } },
              { transform: { position: [6.75, 0.06, -2.5] } },
            ],
          },
        },
      },
      {
        name: "curbs-s",
        input: {
          kind: "part",
          desc: {
            material: "curb-mat",
            geometry: { kind: "boxGeometry", desc: { width: 9.0, height: 0.12, depth: 0.18 } },
            placements: [
              { transform: { position: [0.0, 0.06, 4.5] } },
            ],
          },
        },
      },
      {
        name: "curb-s-inner",
        input: {
          kind: "part",
          desc: {
            material: "curb-mat",
            geometry: { kind: "boxGeometry", desc: { width: 5.2, height: 0.12, depth: 0.18 } },
            placements: [
              { transform: { position: [0.0, 0.06, 2.5] } },
            ],
          },
        },
      },
      {
        name: "curbs-v-outer",
        input: {
          kind: "part",
          desc: {
            material: "curb-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.12, depth: 7.1 } },
            placements: [
              { transform: { position: [-4.5, 0.06, 1.0] } },
              { transform: { position: [4.5, 0.06, 1.0] } },
            ],
          },
        },
      },
      {
        name: "curbs-v-inner",
        input: {
          kind: "part",
          desc: {
            material: "curb-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.12, depth: 7.1 } },
            placements: [
              { transform: { position: [-2.5, 0.06, -1.0] } },
              { transform: { position: [2.5, 0.06, -1.0] } },
            ],
          },
        },
      },

      // Low beveled perimeter rampart walls (north & south) keeping sightlines wide open.
      {
        name: "ramparts-ns",
        input: {
          kind: "part",
          desc: {
            material: "wall-mat",
            geometry: { kind: "boxGeometry", desc: { width: 23.2, height: 0.55, depth: 0.45 } },
            placements: [
              { transform: { position: [0, 0.28, -6.25] } },
              { transform: { position: [0, 0.28, 6.25] } },
            ],
          },
        },
      },
      {
        name: "rampart-caps",
        input: {
          kind: "part",
          desc: {
            material: "wall-cap-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.0, height: 0.24, depth: 0.56 } },
            placements: [
              { transform: { position: [-10, 0.65, -6.25] } },
              { transform: { position: [-6, 0.65, -6.25] } },
              { transform: { position: [-2, 0.65, -6.25] } },
              { transform: { position: [2, 0.65, -6.25] } },
              { transform: { position: [6, 0.65, -6.25] } },
              { transform: { position: [10, 0.65, -6.25] } },
              { transform: { position: [-10, 0.65, 6.25] } },
              { transform: { position: [-6, 0.65, 6.25] } },
              { transform: { position: [-2, 0.65, 6.25] } },
              { transform: { position: [2, 0.65, 6.25] } },
              { transform: { position: [6, 0.65, 6.25] } },
              { transform: { position: [10, 0.65, 6.25] } },
            ],
          },
        },
      },

      // West Raider Spawn Portal (dark iron bastion pillars + crimson war banner).
      {
        name: "gate-pillars",
        input: {
          kind: "part",
          desc: {
            material: "gate-iron-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 2.2, depth: 0.68 } },
            placements: [
              { transform: { position: [-10.35, 1.1, -4.65] } },
              { transform: { position: [-10.35, 1.1, -2.35] } },
            ],
          },
        },
      },
      {
        name: "gate-lintel",
        input: {
          kind: "part",
          desc: {
            material: "gate-iron-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.78, height: 0.45, depth: 3.15 } },
            placements: [{ transform: { position: [-10.35, 2.32, -3.5] } }],
          },
        },
      },
      {
        name: "gate-banner",
        input: {
          kind: "part",
          desc: {
            material: "gate-red-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.85, depth: 1.5 } },
            placements: [{ transform: { position: [-9.95, 1.95, -3.5] } }],
          },
        },
      },

      // Perimeter stylized cypress trees outside the tactical lanes.
      {
        name: "tree-trunks",
        input: {
          kind: "part",
          desc: {
            material: "trunk-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.12, radiusBottom: 0.16, height: 0.6, radialSegments: 8 } },
            placements: [
              { transform: { position: [-9.8, 0.3, 4.6] } },
              { transform: { position: [-8.6, 0.3, 5.1] } },
              { transform: { position: [9.5, 0.3, 4.6] } },
              { transform: { position: [8.4, 0.3, 5.1] } },
              { transform: { position: [-0.8, 0.3, -5.2] } },
              { transform: { position: [1.1, 0.3, -5.1] } },
            ],
          },
        },
      },
      {
        name: "tree-canopies",
        input: {
          kind: "part",
          desc: {
            material: "foliage-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.05, radiusBottom: 0.62, height: 1.45, radialSegments: 8 } },
            placements: [
              { transform: { position: [-9.8, 1.25, 4.6] } },
              { transform: { position: [-8.6, 1.15, 5.1] } },
              { transform: { position: [9.5, 1.25, 4.6] } },
              { transform: { position: [8.4, 1.15, 5.1] } },
              { transform: { position: [-0.8, 1.22, -5.2] } },
              { transform: { position: [1.1, 1.18, -5.1] } },
            ],
          },
        },
      },
    ],
  },
});
