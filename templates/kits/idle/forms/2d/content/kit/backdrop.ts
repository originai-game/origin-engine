import { file } from "@origingame/engine/author";

const PADS_2D: readonly (readonly [number, number])[] = [
  [0.0, 2.83],
  [2.58, 2.16],
  [3.94, 0.49],
  [3.47, -1.42],
  [1.37, -2.66],
  [-1.37, -2.66],
  [-3.47, -1.42],
  [-3.94, 0.49],
  [-2.58, 2.16],
];

const spokeChildren = PADS_2D.map(([x, y], i) => {
  const len = Math.hypot(x, y);
  const angle = Math.atan2(y, x);
  const half = angle * 0.5;
  return {
    name: `spoke-${i}`,
    components: {
      "og.Transform": {
        position: [x * 0.5, y * 0.5, 0.05] as [number, number, number],
        quaternion: [0, 0, Math.sin(half), Math.cos(half)] as [number, number, number, number],
      },
      "og.Sprite": { width: len, height: 0.12, color: [0.16, 0.72, 0.88] as [number, number, number], layer: -5 },
    },
  };
});

const padChildren = PADS_2D.map(([x, y], i) => ({
  name: `pad-${i}`,
  components: {
    "og.Transform": { position: [x, y, 0.08] as [number, number, number] },
    "og.Sprite": { width: 1.25, height: 1.25, color: [0.24, 0.30, 0.40] as [number, number, number], layer: -4 },
  },
  children: [
    {
      name: "trim",
      components: {
        "og.Transform": { position: [0, 0, 0.01] as [number, number, number] },
        "og.Sprite": { width: 1.0, height: 1.0, color: [0.16, 0.56, 0.72] as [number, number, number], layer: -3 },
      },
    },
    {
      name: "inner",
      components: {
        "og.Transform": { position: [0, 0, 0.02] as [number, number, number] },
        "og.Sprite": { width: 0.84, height: 0.84, color: [0.18, 0.23, 0.31] as [number, number, number], layer: -2 },
      },
    },
  ],
}));

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -1] },
      "og.Sprite": { width: 13.4, height: 9.4, color: [0.12, 0.16, 0.23], layer: -10 },
    },
    children: [
      {
        name: "rim",
        components: {
          "og.Transform": { position: [0, 0, 0.01] },
          "og.Sprite": { width: 11.4, height: 7.8, color: [0.22, 0.27, 0.36], layer: -9 },
        },
      },
      {
        name: "deck",
        components: {
          "og.Transform": { position: [0, 0, 0.02] },
          "og.Sprite": { width: 10.6, height: 7.1, color: [0.16, 0.20, 0.28], layer: -8 },
        },
      },
      {
        name: "dais-outer",
        components: {
          "og.Transform": { position: [0, 0, 0.06] },
          "og.Sprite": { width: 2.6, height: 2.6, color: [0.76, 0.56, 0.22], layer: -4 },
        },
      },
      {
        name: "dais-inner",
        components: {
          "og.Transform": { position: [0, 0, 0.07] },
          "og.Sprite": { width: 2.2, height: 2.2, color: [0.24, 0.26, 0.32], layer: -3 },
        },
      },
      ...spokeChildren,
      ...padChildren,
    ],
  },
});
