import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "hit-flash",
    components: {
      "og.Sprite": { width: 1.65, height: 0.72, color: [1.0, 0.90, 0.42], layer: 6 },
    },
    children: [
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0, 0.05] },
          "og.Sprite": { width: 1.28, height: 0.32, color: [1.0, 1.0, 1.0], layer: 7 },
        },
      },
    ],
  },
});
