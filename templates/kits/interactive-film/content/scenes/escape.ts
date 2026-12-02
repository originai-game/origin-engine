import { file, ref } from "@origingame/engine/author";

// Cool moonlit mist departure ending stage (3D & 2.5D).
export default file.scene({
  name: "Escape Ending",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.0,
      bloom: true,
      bloomThreshold: 1.0,
      bloomIntensity: 0.22,
    },
    "og.Sky": {
      enabled: true,
      zenith: [0.014, 0.028, 0.06],
      horizon: [0.09, 0.14, 0.21],
      ground: [0.016, 0.024, 0.036],
      sunSize: 0,
      sunIntensity: 0,
      glow: 0.12,
      stars: 0.55,
      moonSize: 1.6,
      moonDirection: [-0.25, 0.65, 0.72],
    },
  },
  entities: [
    { name: "escape-set", model: ref("base/models/set") },
    {
      name: "escape-lantern-orb",
      model: ref("base/models/lantern"),
      components: { "og.Transform": { position: [0.6, 1.32, 0.2], scale: [0.76, 0.76, 0.76] } },
    },
    {
      name: "escape-moon",
      components: {
        "og.Transform": { position: [-2.5, 5.5, 4.5], quaternion: [-0.4, -0.2, 0, 0.89] },
        "og.DirectionalLight": { color: [0.62, 0.8, 1], intensity: 1.8, shadowSoftness: 0.04 },
      },
    },
    {
      name: "escape-lamp-light",
      components: {
        "og.Transform": { position: [0.6, 1.32, 0.2] },
        "og.PointLight": { color: [0.95, 0.68, 0.38], intensity: 2.8, distance: 8, radius: 0.22 },
      },
    },
  ],
});
