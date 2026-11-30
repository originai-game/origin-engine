import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "herb",
    components: {
      "og.Sprite": { width: 0.55, height: 0.55, color: [0.24, 0.88, 0.5] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/items"), row: "herb" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.85, sensor: true },
    },
  },
});
