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
    // Night under a high moon.
    "og.DayNight": { enabled: true, start: 0, speed: 0 },
    "og.Sky": {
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
        // The sky's sun, under the ground at night: its intensity scales the
        // moonlight too (4: the moon as bright as this key was).
        "og.DirectionalLight": { intensity: 4, angularRadius: 2.29 },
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
