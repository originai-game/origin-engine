import { file } from "@origingame/engine/author";

// Crisp 2D top-down sunlit valley mirroring the 3D landmarks (2D y = -3D z).
export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2.5] },
      "og.Sprite": { width: 32, height: 28, color: [0.22, 0.4, 0.24] },
    },
    children: [
      // Valley perimeter ridge walls mirroring 3D cliff boundaries.
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 13.6, 0.9] },
          "og.Sprite": { width: 32, height: 0.8, color: [0.42, 0.41, 0.4] },
          "og.Collider": { shape: "box", size: [32, 0.8, 1] },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, -13.6, 0.9] },
          "og.Sprite": { width: 32, height: 0.8, color: [0.42, 0.41, 0.4] },
          "og.Collider": { shape: "box", size: [32, 0.8, 1] },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-15.6, 0, 0.9] },
          "og.Sprite": { width: 0.8, height: 28, color: [0.42, 0.41, 0.4] },
          "og.Collider": { shape: "box", size: [0.8, 28, 1] },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [15.6, 0, 0.9] },
          "og.Sprite": { width: 0.8, height: 28, color: [0.42, 0.41, 0.4] },
          "og.Collider": { shape: "box", size: [0.8, 28, 1] },
        },
      },
      // Main trails.
      {
        name: "trail-ns",
        components: {
          "og.Transform": { position: [0, 0.1, 0.4] },
          "og.Sprite": { width: 2.6, height: 15.0, color: [0.68, 0.6, 0.44] },
        },
      },
      {
        name: "trail-ew",
        components: {
          "og.Transform": { position: [0, -0.6, 0.4] },
          "og.Sprite": { width: 17.5, height: 2.4, color: [0.68, 0.6, 0.44] },
        },
      },
      // Camp Outpost (south, y = -6.0).
      {
        name: "outpost-plaza",
        components: {
          "og.Transform": { position: [0, -6.2, 0.5] },
          "og.Sprite": { width: 7.0, height: 4.8, color: [0.54, 0.52, 0.46] },
        },
      },
      {
        name: "outpost-post-w",
        components: {
          "og.Transform": { position: [-2.6, -4.4, 0.8] },
          "og.Sprite": { width: 0.55, height: 0.55, color: [0.96, 0.78, 0.34] },
        },
      },
      {
        name: "outpost-post-e",
        components: {
          "og.Transform": { position: [2.6, -4.4, 0.8] },
          "og.Sprite": { width: 0.55, height: 0.55, color: [0.96, 0.78, 0.34] },
        },
      },
      // Sunlit Grove (west, x = -7.8, y = -0.6).
      {
        name: "grove-glade",
        components: {
          "og.Transform": { position: [-7.8, -0.6, 0.5] },
          "og.Sprite": { width: 7.8, height: 7.4, color: [0.18, 0.46, 0.25] },
        },
      },
      {
        name: "grove-tree-0",
        components: {
          "og.Transform": { position: [-11.2, 2.4, 0.9] },
          "og.Sprite": { width: 2.1, height: 2.1, color: [0.12, 0.34, 0.18] },
        },
      },
      {
        name: "grove-tree-1",
        components: {
          "og.Transform": { position: [-11.5, -3.2, 0.9] },
          "og.Sprite": { width: 2.1, height: 2.1, color: [0.12, 0.34, 0.18] },
        },
      },
      {
        name: "grove-tree-2",
        components: {
          "og.Transform": { position: [-6.4, 3.2, 0.9] },
          "og.Sprite": { width: 1.9, height: 1.9, color: [0.14, 0.38, 0.2] },
        },
      },
      {
        name: "grove-tree-3",
        components: {
          "og.Transform": { position: [-6.0, -4.4, 0.9] },
          "og.Sprite": { width: 1.9, height: 1.9, color: [0.14, 0.38, 0.2] },
        },
      },
      // Ancient Ruins (north, x = 0, y = +6.8).
      {
        name: "ruins-dais",
        components: {
          "og.Transform": { position: [0, 6.8, 0.5] },
          "og.Sprite": { width: 8.8, height: 6.4, color: [0.64, 0.62, 0.56] },
        },
      },
      {
        name: "ruins-col-sw",
        components: {
          "og.Transform": { position: [-3.4, 4.6, 1.0] },
          "og.Sprite": { width: 0.9, height: 0.9, color: [0.84, 0.82, 0.76] },
          "og.Collider": { shape: "box", size: [0.9, 0.9, 1] },
        },
      },
      {
        name: "ruins-col-se",
        components: {
          "og.Transform": { position: [3.4, 4.6, 1.0] },
          "og.Sprite": { width: 0.9, height: 0.9, color: [0.84, 0.82, 0.76] },
          "og.Collider": { shape: "box", size: [0.9, 0.9, 1] },
        },
      },
      {
        name: "ruins-col-nw",
        components: {
          "og.Transform": { position: [-3.4, 9.2, 1.0] },
          "og.Sprite": { width: 0.9, height: 0.9, color: [0.84, 0.82, 0.76] },
          "og.Collider": { shape: "box", size: [0.9, 0.9, 1] },
        },
      },
      {
        name: "ruins-col-ne",
        components: {
          "og.Transform": { position: [3.4, 9.2, 1.0] },
          "og.Sprite": { width: 0.9, height: 0.9, color: [0.84, 0.82, 0.76] },
          "og.Collider": { shape: "box", size: [0.9, 0.9, 1] },
        },
      },
      // Watchtower Ridge (east, x = +8.4, y = -0.6).
      {
        name: "watchtower-pad",
        components: {
          "og.Transform": { position: [8.4, -0.6, 0.5] },
          "og.Sprite": { width: 7.4, height: 6.8, color: [0.54, 0.53, 0.49] },
        },
      },
      {
        name: "watchtower-keep",
        components: {
          "og.Transform": { position: [11.2, -0.6, 1.0] },
          "og.Sprite": { width: 3.1, height: 2.6, color: [0.42, 0.42, 0.44] },
          "og.Collider": { shape: "box", size: [3.1, 2.6, 1] },
        },
      },
      {
        name: "watchtower-banner",
        components: {
          "og.Transform": { position: [9.5, -0.6, 1.1] },
          "og.Sprite": { width: 0.4, height: 0.9, color: [0.86, 0.28, 0.22] },
        },
      },
    ],
  },
});
