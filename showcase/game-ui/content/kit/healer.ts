import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "healer",
    components: {
      "og.Interactable": { holdTicks: 1 },
    },
    children: [
      {
        name: "body",
        model: ref("base/models/characters/mage"),
        components: { "og.Transform": { position: [0, -0.7, 0], scale: [0.62, 0.62, 0.62] } },
      },
    ],
  },
});
