import { file } from "@origingame/engine/author";

// Beyond the Ash Gate: the cold light of the road past the keep, put in place
// when the knight crosses the threshold (src/victory.ts).
export default file.scene({
  name: "Beyond the Ash Gate",
  entities: [
    {
      name: "gate-road-light",
      components: {
        "og.Transform": { position: [0, 3, -14] },
        "og.PointLight": { color: [0.55, 0.7, 1.0], intensity: 30, distance: 14, radius: 0.4 },
      },
    },
    {
      name: "gate-road-ember",
      components: {
        "og.Transform": { position: [0, 1.2, -12] },
        "og.PointLight": { color: [1.0, 0.45, 0.2], intensity: 8, distance: 6, radius: 0.2 },
      },
    },
  ],
});
