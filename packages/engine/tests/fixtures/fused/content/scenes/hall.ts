import { file, ref } from "@origingame/engine/author";

// The in-engine cutscene's set: the camera track moves over it.
export default file.scene({
  name: "Hall",
  resources: {
    "og.DayNight": { enabled: true, start: 18.3, speed: 0 },
    "og.Sky": { stars: 0.5 },
  },
  entities: [
    { name: "hall-set", model: ref("base/models/set") },
    { name: "hall-light", components: { "og.Transform": { position: [-3, 5, 3], quaternion: [-0.399593, -0.239756, 0, 0.884784] }, "og.DirectionalLight": { intensity: 0.67 } } },
  ],
});
