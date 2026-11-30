import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "coin",
    components: {
      "og.Sprite": { width: 0.45, height: 0.45, color: [1, 0.8, 0.2] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "gem" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.7, sensor: true },
    },
  },
});
