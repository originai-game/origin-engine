import { file, ref } from "@origingame/engine/author";

// Warm dawn sanctuary revelation ending stage (3D & 2.5D).
export default file.scene({
  name: "Truth Ending",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.0,
      bloom: true,
      bloomThreshold: 1.0,
      bloomIntensity: 0.28,
    },
    "og.Sky": {
      enabled: true,
      zenith: [0.05, 0.07, 0.15],
      horizon: [0.38, 0.22, 0.11],
      ground: [0.03, 0.024, 0.018],
      sunSize: 0.9,
      sunIntensity: 0.85,
      glow: 0.45,
      stars: 0.2,
      moonSize: 0,
      moonDirection: [-0.42, 0.7, 0.56],
    },
  },
  entities: [
    { name: "truth-set", model: ref("base/models/set") },
    {
      name: "truth-lantern-orb",
      model: ref("base/models/lantern"),
      components: { "og.Transform": { position: [0.6, 1.32, 0.2], scale: [1.22, 1.22, 1.22] } },
    },
    {
      name: "truth-dawn-light",
      components: {
        "og.Transform": { position: [4, 4, 3], quaternion: [-0.34, 0.36, 0, 0.87] },
        "og.DirectionalLight": { color: [1, 0.82, 0.56], intensity: 2.0, shadowSoftness: 0.03 },
      },
    },
    {
      name: "truth-lamp-light",
      components: {
        "og.Transform": { position: [0.6, 1.35, 0.2] },
        "og.PointLight": { color: [1, 0.82, 0.48], intensity: 7.5, distance: 14, radius: 0.3 },
      },
    },
  ],
});
