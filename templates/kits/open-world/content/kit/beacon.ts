import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "beacon",
    model: ref("base/kit/beacon-model"),
    components: {
      "og.Interactable": { priority: 10, holdTicks: 0, disabled: false },
      "og.Toggle": { on: false, plate: false },
    },
    children: [
      {
        name: "flame",
        model: ref("base/kit/beacon-flame-model"),
        components: {
          "og.Transform": { position: [0, 0, 0], scale: [0.01, 0.01, 0.01] },
        },
      },
    ],
  },
});
