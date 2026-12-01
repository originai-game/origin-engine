import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "energy",
    components: {
      "og.Sprite": { width: 0.52, height: 0.52, color: [0.14, 0.86, 0.98] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "energy" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.74, sensor: true },
    },
  },
});
