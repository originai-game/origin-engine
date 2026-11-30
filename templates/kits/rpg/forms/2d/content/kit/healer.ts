import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "healer",
    components: {
      "og.Sprite": { width: 0.75, height: 0.95, color: [0.96, 0.76, 0.24] },
      "og.Interactable": { holdTicks: 1 },
    },
  },
});
