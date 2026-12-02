import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "supply-medkit",
    components: {
      "og.Sprite": { width: 0.58, height: 0.58, color: [0.18, 0.88, 0.5] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/pickups"), row: "medkit" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.95, sensor: true },
    },
  },
});
