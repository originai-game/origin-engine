import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "checkpoint",
    model: ref("base/kit/checkpoint-model"),
    components: {},
    children: [
      {
        name: "beacon",
        model: ref("base/kit/checkpoint-orb-model"),
        components: {
          "og.Transform": { position: [0, 1.72, 0], scale: [0.01, 0.01, 0.01] },
          "og.PointLight": { color: [0.24, 0.98, 0.72], intensity: 0, distance: 6.5 },
        },
      },
    ],
  },
});
