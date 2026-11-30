import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "herb",
    model: ref("base/kit/herb-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/items"), row: "herb" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.9, sensor: true },
    },
  },
});
