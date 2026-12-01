import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pillar",
    components: {
      "og.Sprite": { width: 1.35, height: 1.35, color: [0.68, 0.64, 0.58] },
      "og.Collider": { shape: "box", size: [1.35, 1.35, 1], layers: 1 },
    },
    children: [
      {
        name: "cap",
        components: {
          "og.Transform": { position: [0, 0, 0.1] },
          "og.Sprite": { width: 0.85, height: 0.85, color: [0.82, 0.78, 0.72] },
        },
      },
    ],
  },
});
