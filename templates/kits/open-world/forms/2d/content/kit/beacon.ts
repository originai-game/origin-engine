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
        name: "glow",
        components: {
          "og.Transform": { position: [0, 0, 0.1], scale: [0.01, 0.01, 1] },
          "og.Sprite": { width: 2.2, height: 2.2, color: [1.0, 0.72, 0.18], opacity: 0.42 },
        },
      },
      {
        name: "flame",
        components: {
          "og.Transform": { position: [0, 0, 0.2], scale: [0.01, 0.01, 1] },
          "og.Sprite": { width: 1.0, height: 1.0, color: [1.0, 0.88, 0.3] },
        },
      },
    ],
  },
});
