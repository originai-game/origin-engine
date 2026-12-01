import { file, ref } from "@origingame/engine/author";

// Moonlit night courtyard live stage (3D & 2.5D).
export default file.scene({
  name: "Courtyard",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.0,
      bloom: true,
      bloomThreshold: 1.0,
      bloomIntensity: 0.25,
    },
    "og.Sky": {
      enabled: true,
      zenith: [0.012, 0.02, 0.05],
      horizon: [0.055, 0.075, 0.125],
      ground: [0.014, 0.013, 0.018],
      sunSize: 0,
      sunIntensity: 0,
      glow: 0,
      stars: 0.9,
      moonSize: 1.3,
      moonDirection: [-0.42, 0.7, 0.56],
    },
  },
  entities: [
    { name: "set", model: ref("base/models/set") },
    {
      name: "lantern-orb",
      model: ref("base/models/lantern"),
      components: { "og.Transform": { position: [0.6, 1.3, 0.2] } },
    },
    {
      name: "moon",
      components: {
        "og.Transform": { position: [-3, 5, 4], quaternion: [-0.399593, -0.239756, 0, 0.884784] },
        "og.DirectionalLight": { color: [0.58, 0.72, 0.98], intensity: 1.4, shadowSoftness: 0.02 },
      },
    },
    {
      name: "lamp-light",
      components: {
        "og.Transform": { position: [0.6, 1.35, 0.2] },
        "og.PointLight": { color: [1, 0.74, 0.42], intensity: 6.5, distance: 12, radius: 0.25 },
      },
    },
    {
      name: "arch-rim",
      components: {
        "og.Transform": { position: [-1.4, 2.4, -2.4] },
        "og.PointLight": { color: [0.38, 0.58, 0.98], intensity: 2.6, distance: 11, radius: 0.4 },
      },
    },
  ],
});
