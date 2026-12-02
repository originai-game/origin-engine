import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Gem Vault Board",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.08,
      bloom: true,
      bloomThreshold: 1.05,
      bloomIntensity: 0.24,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.46071, -0.22034, -0.12019, 0.85132] },
        "og.DirectionalLight": { color: [1.0, 0.96, 0.90], intensity: 0.7 },
      },
    },
    {
      name: "fill-light",
      components: {
        "og.Transform": { position: [-5.5, 6.0, 5.5] },
        "og.PointLight": { color: [0.68, 0.82, 1.0], intensity: 28, distance: 22, radius: 1.5 },
      },
    },
    {
      name: "kit-cursor",
      prefab: ref("base/kit/cursor"),
      components: { "og.Transform": { position: [0, 0, 0] } },
    },
    {
      name: "kit-select",
      prefab: ref("base/kit/select"),
      components: { "og.Transform": { position: [0, -20, 0], scale: [0.0001, 0.0001, 0.0001] } },
    },
  ],
});
