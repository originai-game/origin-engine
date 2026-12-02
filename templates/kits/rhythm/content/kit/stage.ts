import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Neon Pulse Highway",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.05,
      bloom: true,
      bloomThreshold: 1.05,
      bloomIntensity: 0.28,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.42, -0.18, -0.09, 0.885] },
        "og.DirectionalLight": { color: [0.92, 0.96, 1.0], intensity: 0.63 },
      },
    },
    {
      name: "stage-fill",
      components: {
        "og.Transform": { position: [0, 6.5, -2.5] },
        "og.PointLight": { color: [1.0, 0.58, 0.88], intensity: 24, distance: 28 },
      },
    },
    { name: "receptor-0", prefab: ref("base/kit/receptor-0"), components: { "og.Transform": { position: [-2.7, 0.04, 2.6] } } },
    { name: "receptor-1", prefab: ref("base/kit/receptor-1"), components: { "og.Transform": { position: [-0.9, 0.04, 2.6] } } },
    { name: "receptor-2", prefab: ref("base/kit/receptor-2"), components: { "og.Transform": { position: [0.9, 0.04, 2.6] } } },
    { name: "receptor-3", prefab: ref("base/kit/receptor-3"), components: { "og.Transform": { position: [2.7, 0.04, 2.6] } } },
    { name: "flash-0", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [-2.7, 0.08, 2.6], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "flash-1", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [-0.9, 0.08, 2.6], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "flash-2", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [0.9, 0.08, 2.6], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "flash-3", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [2.7, 0.08, 2.6], scale: [0.0001, 0.0001, 0.0001] } } },
  ],
});
