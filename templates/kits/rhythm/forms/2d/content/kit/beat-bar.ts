import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "beat-bar",
    components: {
      "og.Sprite": { width: 7.24, height: 0.07, color: [0.32, 0.44, 0.70], layer: 2 },
    },
  },
});
