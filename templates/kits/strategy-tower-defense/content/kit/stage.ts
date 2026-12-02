import { file, ref } from "@origingame/engine/author";

const LANE_3D: [number, number, number][] = [
  [-10.0, 0.08, -3.5],
  [-4.3, 0.08, -3.5],
  [-3.5, 0.08, -2.7],
  [-3.5, 0.08, 2.7],
  [-2.7, 0.08, 3.5],
  [2.7, 0.08, 3.5],
  [3.5, 0.08, 2.7],
  [3.5, 0.08, -2.7],
  [4.3, 0.08, -3.5],
  [9.8, 0.08, -3.5],
];

const PADS: readonly (readonly [string, number, number])[] = [
  ["pad-0", -6.8, -0.6],
  ["pad-1", 0.0, -1.8],
  ["pad-2", 0.0, 0.9],
  ["pad-3", -6.8, 2.3],
  ["pad-4", 6.8, 1.9],
  ["pad-5", 6.8, -0.6],
];

export default file.scene({
  name: "Citadel Bastion",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.05,
      bloom: true,
      bloomThreshold: 1.1,
      bloomIntensity: 0.22,
    },
  },
  paths: {
    "creep-lane": {
      points: LANE_3D,
      kind: "linear",
      closed: false,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.42, -0.26, -0.12, 0.86] },
        "og.DirectionalLight": { color: [1.0, 0.97, 0.92], intensity: 1.95 },
      },
    },
    {
      name: "fill-light",
      components: {
        "og.Transform": { position: [-3, 10, 6] },
        "og.PointLight": { color: [0.82, 0.90, 1.0], intensity: 36, distance: 42 },
      },
    },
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
          distance: 23,
          minDistance: 13,
          maxDistance: 34,
          pitch: 0.84,
          yaw: 0.38,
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
        "og.Transform": { position: [10.3, 0, -3.5] },
      },
    },
    ...PADS.map(([name, x, z]) => ({
      name,
      prefab: ref("base/kit/pad"),
      components: {
        "og.Transform": { position: [x, 0, z] as [number, number, number] },
      },
    })),
    {
      name: "kit-cursor",
      prefab: ref("base/kit/cursor"),
      components: {
        "og.Transform": { position: [-6.8, 0, -0.6] },
      },
    },
    {
      name: "kit-range-ring",
      prefab: ref("base/kit/range-ring"),
      components: {
        "og.Transform": { position: [-6.8, 0.04, -0.6], scale: [6.4, 1, 6.4] },
      },
    },
  ],
});
