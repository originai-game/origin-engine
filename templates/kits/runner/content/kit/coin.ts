import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "coin",
    model: ref("base/kit/coin-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "coin" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.72, sensor: true },
    },
  },
});
