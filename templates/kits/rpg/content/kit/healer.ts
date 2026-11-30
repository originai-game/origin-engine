import { file } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "healer", components: {
  "og.Sprite": { width: 0.7, height: 0.9, color: [1, 0.75, 0.2] },
  "og.Interactable": { holdTicks: 1 },
} } });
