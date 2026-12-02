import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "checkpoint",
    components: {},
    children: [
      {
        name: "pole",
        components: {
          "og.Transform": { position: [0, 0.75, 0] },
          "og.Sprite": { width: 0.32, height: 1.5, color: [0.42, 0.56, 0.72] },
        },
      },
      {
        name: "beacon",
        components: {
          "og.Transform": { position: [0, 1.72, 0.05], scale: [0.01, 0.01, 1] },
          "og.Sprite": { width: 0.44, height: 0.44, color: [0.24, 0.98, 0.72] },
        },
      },
    ],
  },
});
