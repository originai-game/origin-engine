import { file } from "@origingame/engine/author";
export default file.prefab({ entity: {
  name: "kit-backdrop",
  components: {
    "og.Transform": { position: [0, 0, -1] },
    "og.Sprite": { width: 22, height: 13, color: [0.04, 0.06, 0.09], layer: -10 },
  },
} });
