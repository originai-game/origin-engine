import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "shield",
    components: {
      "og.Sprite": { width: 0.56, height: 0.64, color: [0.18, 0.84, 0.50] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "shield" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.78, sensor: true },
    },
  },
});
