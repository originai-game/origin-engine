import { file } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "ledge", components: {
  "og.Sprite": { width: 2.3, height: 0.4, color: [0.3, 0.4, 0.55] },
  "og.Collider": { shape: "box", size: [2.3, 0.4, 1] },
} } });
