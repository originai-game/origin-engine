import { file, ref } from "@origingame/engine/author";

// 2D XY lane coordinates (y2d = -z3d).
const LANE_2D: [number, number, number][] = [
  [-10.0, 3.5, 0.08],
  [-4.3, 3.5, 0.08],
  [-3.5, 2.7, 0.08],
  [-3.5, -2.7, 0.08],
  [-2.7, -3.5, 0.08],
  [2.7, -3.5, 0.08],
  [3.5, -2.7, 0.08],
  [3.5, 2.7, 0.08],
  [4.3, 3.5, 0.08],
  [9.8, 3.5, 0.08],
];

const PADS_2D: readonly (readonly [string, number, number])[] = [
  ["pad-0", -6.8, 0.6],
  ["pad-1", 0.0, 1.8],
  ["pad-2", 0.0, -0.9],
  ["pad-3", -6.8, -2.3],
  ["pad-4", 6.8, -1.9],
  ["pad-5", 6.8, 0.6],
];

export default file.scene({
  name: "Citadel Bastion 2D",
  paths: {
    "creep-lane": {
      points: LANE_2D,
      kind: "linear",
      closed: false,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "kit-cam-anchor",
      components: {
        "og.Transform": { position: [0, 0, 0] },
        "og.PanCamera": {
          panAction: "kit.pan",
          zoomAction: "kit.zoom",
          dragButton: "right",
          panSpeed: 13,
          zoomSpeed: 1.4,
          smoothTime: 0.12,
          distance: 20,
          minDistance: 12,
          maxDistance: 32,
          pitch: 0.95,
          yaw: 0,
          minZoom: 0.65,
          maxZoom: 1.8,
          clamp: true,
          boundsMin: [-6.5, -4.5],
          boundsMax: [6.5, 4.5],
          enabled: true,
        },
      },
    },
    {
      name: "kit-keep",
      prefab: ref("base/kit/keep"),
      components: {
        "og.Transform": { position: [10.3, 3.5, 0] },
      },
    },
    ...PADS_2D.map(([name, x, y]) => ({
      name,
      prefab: ref("base/kit/pad"),
      components: {
        "og.Transform": { position: [x, y, 0] as [number, number, number] },
      },
    })),
    {
      name: "kit-cursor",
      prefab: ref("base/kit/cursor"),
      components: {
        "og.Transform": { position: [-6.8, 0.6, 0.05] },
      },
    },
    {
      name: "kit-range-ring",
      prefab: ref("base/kit/range-ring"),
      components: {
        "og.Transform": { position: [-6.8, 0.6, 0.02], scale: [6.4, 6.4, 1] },
      },
    },
  ],
});
