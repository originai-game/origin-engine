import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "shield",
    model: ref("base/kit/shield-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "shield" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.82, sensor: true },
    },
  },
});
