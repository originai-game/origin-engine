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
    // Midnight under a full moon up over the courtyard: the moon keys the
    // light, the stars out round it.
    "og.DayNight": { enabled: true, start: 0, speed: 0 },
    "og.Sky": {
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
        // The sky's sun, under the ground at midnight: its intensity scales
        // the moonlight too (3.1: the moon as bright as this key was).
        "og.DirectionalLight": { intensity: 3.1, angularRadius: 1.15 },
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
