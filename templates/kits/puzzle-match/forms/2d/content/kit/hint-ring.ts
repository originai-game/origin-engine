import { file } from "@origingame/engine/author";

// Soft luminous 2D emerald-gold highlight frame pulsing around idle-hint gems.
export default file.prefab({
  entity: {
    name: "hint-ring",
    children: [
      {
        name: "top",
        components: {
          "og.Transform": { position: [0, 0.43, 0] },
          "og.Sprite": { width: 0.90, height: 0.07, color: [0.42, 1.0, 0.72], opacity: 0.88, layer: 11 },
        },
      },
      {
        name: "bottom",
        components: {
          "og.Transform": { position: [0, -0.43, 0] },
          "og.Sprite": { width: 0.90, height: 0.07, color: [0.42, 1.0, 0.72], opacity: 0.88, layer: 11 },
        },
      },
      {
        name: "left",
        components: {
          "og.Transform": { position: [-0.43, 0, 0] },
          "og.Sprite": { width: 0.07, height: 0.90, color: [0.42, 1.0, 0.72], opacity: 0.88, layer: 11 },
        },
      },
      {
        name: "right",
        components: {
          "og.Transform": { position: [0.43, 0, 0] },
          "og.Sprite": { width: 0.07, height: 0.90, color: [0.42, 1.0, 0.72], opacity: 0.88, layer: 11 },
        },
      },
    ],
  },
});
