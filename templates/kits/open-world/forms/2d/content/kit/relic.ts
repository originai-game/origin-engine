import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "relic",
    components: {
      "og.Sprite": { width: 0.68, height: 0.68, color: [0.98, 0.78, 0.24] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/relics"), row: "amber-shard" }, count: 1 },
      "og.Collider": { shape: "box", size: [1.3, 1.3, 1], sensor: true },
    },
  },
});
