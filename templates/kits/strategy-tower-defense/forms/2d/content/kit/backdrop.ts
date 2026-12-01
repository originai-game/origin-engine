import { file } from "@origingame/engine/author";

// Crisp 2D top-down fortress courtyard matching the 3D/2.5D S-curve layout (y2d = -z3d).
export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
    },
    children: [
      // Outer stone border frame.
      {
        name: "cliff-border",
        components: {
          "og.Transform": { position: [0, 0, -0.2] },
          "og.Sprite": { width: 25.0, height: 14.4, color: [0.54, 0.57, 0.61], layer: -20 },
        },
      },
      // Sunlit meadow floor.
      {
        name: "meadow",
        components: {
          "og.Transform": { position: [0, 0, -0.1] },
          "og.Sprite": { width: 23.6, height: 13.0, color: [0.43, 0.64, 0.37], layer: -18 },
        },
      },
      // Subtle center meadow inlay.
      {
        name: "meadow-inlay",
        components: {
          "og.Transform": { position: [0, 0.2, -0.05] },
          "og.Sprite": { width: 4.8, height: 5.0, color: [0.49, 0.70, 0.41], layer: -17 },
        },
      },
      // North & South ramparts.
      {
        name: "rampart-n",
        components: {
          "og.Transform": { position: [0, 6.25, 0] },
          "og.Sprite": { width: 23.2, height: 0.52, color: [0.78, 0.77, 0.73], layer: -16 },
        },
      },
      {
        name: "rampart-s",
        components: {
          "og.Transform": { position: [0, -6.25, 0] },
          "og.Sprite": { width: 23.2, height: 0.52, color: [0.78, 0.77, 0.73], layer: -16 },
        },
      },
      // Dark stone road curb outlines (slightly wider behind the flagstones).
      {
        name: "curb-nw",
        components: {
          "og.Transform": { position: [-6.3, 3.5, 0.02] },
          "og.Sprite": { width: 7.8, height: 2.18, color: [0.58, 0.55, 0.50], layer: -14 },
        },
      },
      {
        name: "curb-w",
        components: {
          "og.Transform": { position: [-3.5, 0.0, 0.02] },
          "og.Sprite": { width: 2.18, height: 9.18, color: [0.58, 0.55, 0.50], layer: -14 },
        },
      },
      {
        name: "curb-s",
        components: {
          "og.Transform": { position: [0.0, -3.5, 0.02] },
          "og.Sprite": { width: 9.18, height: 2.18, color: [0.58, 0.55, 0.50], layer: -14 },
        },
      },
      {
        name: "curb-e",
        components: {
          "og.Transform": { position: [3.5, 0.0, 0.02] },
          "og.Sprite": { width: 2.18, height: 9.18, color: [0.58, 0.55, 0.50], layer: -14 },
        },
      },
      {
        name: "curb-ne",
        components: {
          "og.Transform": { position: [6.3, 3.5, 0.02] },
          "og.Sprite": { width: 7.8, height: 2.18, color: [0.58, 0.55, 0.50], layer: -14 },
        },
      },
      // Warm flagstone S-curve road segments.
      {
        name: "road-nw",
        components: {
          "og.Transform": { position: [-6.3, 3.5, 0.05] },
          "og.Sprite": { width: 7.45, height: 1.82, color: [0.82, 0.77, 0.66], layer: -12 },
        },
      },
      {
        name: "road-w",
        components: {
          "og.Transform": { position: [-3.5, 0.0, 0.05] },
          "og.Sprite": { width: 1.82, height: 8.82, color: [0.82, 0.77, 0.66], layer: -12 },
        },
      },
      {
        name: "road-s",
        components: {
          "og.Transform": { position: [0.0, -3.5, 0.05] },
          "og.Sprite": { width: 8.82, height: 1.82, color: [0.82, 0.77, 0.66], layer: -12 },
        },
      },
      {
        name: "road-e",
        components: {
          "og.Transform": { position: [3.5, 0.0, 0.05] },
          "og.Sprite": { width: 1.82, height: 8.82, color: [0.82, 0.77, 0.66], layer: -12 },
        },
      },
      {
        name: "road-ne",
        components: {
          "og.Transform": { position: [6.3, 3.5, 0.05] },
          "og.Sprite": { width: 7.45, height: 1.82, color: [0.82, 0.77, 0.66], layer: -12 },
        },
      },
      // West Raider Spawn Portal (dark iron archway + crimson banner).
      {
        name: "west-gate-frame",
        components: {
          "og.Transform": { position: [-10.35, 3.5, 0.1] },
          "og.Sprite": { width: 0.9, height: 3.1, color: [0.24, 0.25, 0.30], layer: -8 },
        },
      },
      {
        name: "west-gate-banner",
        components: {
          "og.Transform": { position: [-9.95, 3.5, 0.12] },
          "og.Sprite": { width: 0.32, height: 1.6, color: [0.88, 0.22, 0.20], layer: -7 },
        },
      },
      // Decorative outer cypress tree dots.
      {
        name: "tree-sw1",
        components: {
          "og.Transform": { position: [-9.8, -4.6, 0.1] },
          "og.Sprite": { width: 1.15, height: 1.15, color: [0.24, 0.48, 0.25], layer: -9 },
        },
      },
      {
        name: "tree-sw2",
        components: {
          "og.Transform": { position: [-8.6, -5.1, 0.1] },
          "og.Sprite": { width: 0.95, height: 0.95, color: [0.28, 0.54, 0.28], layer: -9 },
        },
      },
      {
        name: "tree-se1",
        components: {
          "og.Transform": { position: [9.5, -4.6, 0.1] },
          "og.Sprite": { width: 1.15, height: 1.15, color: [0.24, 0.48, 0.25], layer: -9 },
        },
      },
      {
        name: "tree-se2",
        components: {
          "og.Transform": { position: [8.4, -5.1, 0.1] },
          "og.Sprite": { width: 0.95, height: 0.95, color: [0.28, 0.54, 0.28], layer: -9 },
        },
      },
    ],
  },
});
