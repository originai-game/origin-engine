import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "coin",
    model: ref("base/kit/gem-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "gem" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.75, sensor: true },
    },
  },
});
