import { file } from "@origingame/engine/author";

const beatStripes = [-1.4, 0.6, 2.6, 4.6, 6.6].map((y, idx) => ({
  name: `beat-line-${idx}`,
  components: {
    "og.Transform": { position: [0, y, 0.22] as [number, number, number] },
    "og.Sprite": { width: 7.2, height: 0.06, color: [0.24, 0.31, 0.48] as [number, number, number] },
  },
}));

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
      "og.Sprite": { width: 32, height: 18, color: [0.045, 0.06, 0.11], layer: -10 },
    },
    children: [
      // Dark highway deck
      {
        name: "deck",
        components: {
          "og.Transform": { position: [0, 0.2, 0.1] },
          "og.Sprite": { width: 7.6, height: 15.6, color: [0.08, 0.10, 0.17] },
        },
      },
      // Four lane columns
      {
        name: "lane-0",
        components: {
          "og.Transform": { position: [-2.7, 0.2, 0.15] },
          "og.Sprite": { width: 1.56, height: 15.2, color: [0.07, 0.15, 0.22] },
        },
      },
      {
        name: "lane-1",
        components: {
          "og.Transform": { position: [-0.9, 0.2, 0.15] },
          "og.Sprite": { width: 1.56, height: 15.2, color: [0.07, 0.18, 0.15] },
        },
      },
      {
        name: "lane-2",
        components: {
          "og.Transform": { position: [0.9, 0.2, 0.15] },
          "og.Sprite": { width: 1.56, height: 15.2, color: [0.18, 0.15, 0.08] },
        },
      },
      {
        name: "lane-3",
        components: {
          "og.Transform": { position: [2.7, 0.2, 0.15] },
          "og.Sprite": { width: 1.56, height: 15.2, color: [0.19, 0.08, 0.16] },
        },
      },
      // Lane dividers
      {
        name: "div-0",
        components: {
          "og.Transform": { position: [-1.8, 0.2, 0.25] },
          "og.Sprite": { width: 0.07, height: 15.2, color: [0.34, 0.44, 0.64] },
        },
      },
      {
        name: "div-1",
        components: {
          "og.Transform": { position: [0.0, 0.2, 0.25] },
          "og.Sprite": { width: 0.07, height: 15.2, color: [0.34, 0.44, 0.64] },
        },
      },
      {
        name: "div-2",
        components: {
          "og.Transform": { position: [1.8, 0.2, 0.25] },
          "og.Sprite": { width: 0.07, height: 15.2, color: [0.34, 0.44, 0.64] },
        },
      },
      ...beatStripes,
      // Outer metallic rails + neon inner trim
      {
        name: "rail-left",
        components: {
          "og.Transform": { position: [-4.0, 0.2, 0.28] },
          "og.Sprite": { width: 0.36, height: 15.6, color: [0.24, 0.29, 0.40] },
        },
      },
      {
        name: "rail-left-neon",
        components: {
          "og.Transform": { position: [-3.76, 0.2, 0.32] },
          "og.Sprite": { width: 0.10, height: 15.4, color: [0.16, 0.88, 1.0] },
        },
      },
      {
        name: "rail-right",
        components: {
          "og.Transform": { position: [4.0, 0.2, 0.28] },
          "og.Sprite": { width: 0.36, height: 15.6, color: [0.24, 0.29, 0.40] },
        },
      },
      {
        name: "rail-right-neon",
        components: {
          "og.Transform": { position: [3.76, 0.2, 0.32] },
          "og.Sprite": { width: 0.10, height: 15.4, color: [1.0, 0.30, 0.68] },
        },
      },
      // Glowing gold strike-zone bar at y = -3.4
      {
        name: "strike-bar-glow",
        components: {
          "og.Transform": { position: [0, -3.4, 0.34] },
          "og.Sprite": { width: 7.6, height: 0.32, color: [0.55, 0.42, 0.12] },
        },
      },
      {
        name: "strike-bar-core",
        components: {
          "og.Transform": { position: [0, -3.4, 0.38] },
          "og.Sprite": { width: 7.5, height: 0.11, color: [1.0, 0.86, 0.28] },
        },
      },
    ],
  },
});
