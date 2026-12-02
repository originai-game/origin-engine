import { file, ref } from "@origingame/engine/author";

// Twilight indigo vigil sanctuary ending stage (3D & 2.5D), distinct from moonlit courtyard, mist escape, and dawn truth.
export default file.scene({
  name: "Vigil Ending",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.0,
      bloom: true,
      bloomThreshold: 0.95,
      bloomIntensity: 0.3,
    },
    // The last of the twilight, the sun some 10° under the horizon, a
    // moon up over the vigil keying the light.
    "og.DayNight": { enabled: true, start: 19.0, speed: 0 },
    "og.Sky": {
      stars: 0.72,
      moonSize: 0.95,
      moonDirection: [0.46, 0.54, 0.68],
    },
  },
  entities: [
    { name: "vigil-set", model: ref("base/models/set") },
    {
      name: "vigil-lantern-orb",
      model: ref("base/models/lantern"),
      components: { "og.Transform": { position: [0.6, 1.32, 0.2], scale: [1.04, 1.04, 1.04] } },
    },
    {
      name: "vigil-twilight-key",
      components: {
        "og.Transform": { position: [3.2, 4.6, 3.6], quaternion: [-0.36, 0.28, 0, 0.89] },
        // The sky's sun, set: its intensity scales the moonlight too (3.2:
        // the moon as bright as this key was).
        "og.DirectionalLight": { intensity: 3.2, angularRadius: 1.72 },
      },
    },
    {
      name: "vigil-ember",
      components: {
        "og.Transform": { position: [0.6, 1.38, 0.2] },
        "og.PointLight": { color: [1.0, 0.62, 0.26], intensity: 6.2, distance: 12, radius: 0.28 },
      },
    },
    {
      name: "vigil-arch-rim",
      components: {
        "og.Transform": { position: [-1.6, 2.3, -1.9] },
        "og.PointLight": { color: [0.85, 0.45, 0.68], intensity: 3.1, distance: 11, radius: 0.38 },
      },
    },
  ],
});
