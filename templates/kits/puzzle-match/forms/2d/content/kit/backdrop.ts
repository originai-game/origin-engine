import { file } from "@origingame/engine/author";

const CELL = 1.18;
const tiles = [];

for (let r = 0; r < 6; r++) {
  for (let c = 0; c < 6; c++) {
    const x = (c - 2.5) * CELL;
    const y = (2.5 - r) * CELL;
    const light = (r + c) % 2 === 0;
    tiles.push({
      name: `tile-${r}-${c}`,
      components: {
        "og.Transform": { position: [x, y, 0] as [number, number, number] },
        "og.Sprite": {
          width: 1.08,
          height: 1.08,
          color: (light ? [0.18, 0.22, 0.30] : [0.12, 0.15, 0.21]) as [number, number, number],
          layer: -2,
        },
      },
    });
  }
}

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    children: [
      {
        name: "outer-shadow",
        components: {
          "og.Transform": { position: [0, 0, 0] },
          "og.Sprite": { width: 8.65, height: 8.65, color: [0.05, 0.06, 0.09], layer: -10 },
        },
      },
      {
        name: "stone-rim",
        components: {
          "og.Transform": { position: [0, 0, 0] },
          "og.Sprite": { width: 8.24, height: 8.24, color: [0.34, 0.36, 0.42], layer: -8 },
        },
      },
      {
        name: "gold-inlay",
        components: {
          "og.Transform": { position: [0, 0, 0] },
          "og.Sprite": { width: 7.56, height: 7.56, color: [0.84, 0.66, 0.24], layer: -6 },
        },
      },
      {
        name: "socket-bed",
        components: {
          "og.Transform": { position: [0, 0, 0] },
          "og.Sprite": { width: 7.34, height: 7.34, color: [0.07, 0.09, 0.13], layer: -4 },
        },
      },
      {
        name: "corner-nw",
        components: {
          "og.Transform": { position: [-3.92, 3.92, 0] },
          "og.Sprite": { width: 0.56, height: 0.56, color: [0.96, 0.78, 0.32], layer: -5 },
        },
      },
      {
        name: "corner-ne",
        components: {
          "og.Transform": { position: [3.92, 3.92, 0] },
          "og.Sprite": { width: 0.56, height: 0.56, color: [0.96, 0.78, 0.32], layer: -5 },
        },
      },
      {
        name: "corner-sw",
        components: {
          "og.Transform": { position: [-3.92, -3.92, 0] },
          "og.Sprite": { width: 0.56, height: 0.56, color: [0.96, 0.78, 0.32], layer: -5 },
        },
      },
      {
        name: "corner-se",
        components: {
          "og.Transform": { position: [3.92, -3.92, 0] },
          "og.Sprite": { width: 0.56, height: 0.56, color: [0.96, 0.78, 0.32], layer: -5 },
        },
      },
      ...tiles,
    ],
  },
});
