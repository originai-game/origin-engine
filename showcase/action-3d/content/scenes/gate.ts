import { file } from "@origingame/engine/author";

// Beyond the Ash Gate: the cold silver moonlight of the causeway leading
// toward the inner citadel, put in place when the knight crosses the threshold
// (src/victory.ts).
export default file.scene({
  name: "Beyond the Ash Gate",
  entities: [
    {
      name: "gate-road-light",
      components: {
        "og.Transform": { position: [0, 3.6, -15] },
        "og.PointLight": { color: [0.58, 0.74, 1.0], intensity: 36, distance: 18, radius: 0.45 },
      },
    },
    {
      name: "gate-road-ember",
      components: {
        "og.Transform": { position: [0, 1.4, -12.5] },
        "og.PointLight": { color: [1.0, 0.5, 0.22], intensity: 12, distance: 8, radius: 0.25 },
      },
    },
    {
      name: "gate-road-citadel-beacon",
      components: {
        "og.Transform": { position: [0, 5.5, -24] },
        "og.PointLight": { color: [1.0, 0.52, 0.2], intensity: 48, distance: 26, radius: 0.8 },
      },
    },
  ],
});
