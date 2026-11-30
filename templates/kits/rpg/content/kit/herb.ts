import { file } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "herb", components: {
  "og.Sprite": { width: 0.4, height: 0.6, color: [0.3, 0.9, 0.4] },
  "og.Interactable": { holdTicks: 1 },
} } });
