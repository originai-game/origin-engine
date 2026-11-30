import { file } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "player", components: {
  "og.Sprite": { width: 0.6, height: 0.8, color: [0.15, 0.8, 0.95] },
  "og.Interactor": { action: "kit.interact", range: 1.5, cone: 0, sight: false, rule: "nearest" },
  "og.Container": { slots: 3, stack: "maxStack" },
} } });
