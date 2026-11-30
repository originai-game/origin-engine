import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "healer",
    model: ref("base/kit/healer-model"),
    components: {
      "og.Interactable": { holdTicks: 1 },
    },
  },
});
