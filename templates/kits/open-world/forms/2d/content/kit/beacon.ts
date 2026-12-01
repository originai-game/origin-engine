import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "beacon",
    components: {
      "og.Sprite": { width: 1.25, height: 1.25, color: [0.3, 0.56, 0.68] },
      "og.Interactable": { priority: 10, holdTicks: 0, disabled: false },
      "og.Toggle": { on: false, plate: false },
    },
    children: [
      {
        name: "flame",
        components: {
          "og.Transform": { position: [0, 0, 0.2], scale: [0.01, 0.01, 1] },
          "og.Sprite": { width: 0.95, height: 0.95, color: [1.0, 0.84, 0.26] },
        },
      },
    ],
  },
});
