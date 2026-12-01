import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "relic",
    model: ref("base/kit/relic-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/relics"), row: "amber-shard" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 1.0, sensor: true },
    },
  },
});
