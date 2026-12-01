import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "coin",
    components: {
      "og.Sprite": { width: 0.44, height: 0.44, color: [1.0, 0.80, 0.18] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "coin" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.68, sensor: true },
    },
  },
});
