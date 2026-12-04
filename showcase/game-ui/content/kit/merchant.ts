import { file, ref } from "@origingame/engine/author";

// Sable, the hooded trader at the market stall: talking to her opens the shop.
export default file.prefab({
  entity: {
    name: "merchant",
    components: {
      "og.Interactable": { holdTicks: 1 },
      "og.Container": { slots: 12, stack: "maxStack" },
    },
    children: [
      {
        name: "body",
        model: ref("base/models/characters/rogue-hooded"),
        components: { "og.Transform": { position: [0, -0.7, 0], scale: [0.62, 0.62, 0.62] } },
      },
    ],
  },
});
