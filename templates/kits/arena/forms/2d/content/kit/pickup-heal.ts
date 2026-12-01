import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pickup-heal",
    components: {
      "og.Sprite": { width: 0.62, height: 0.62, color: [0.2, 0.88, 0.52] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/pickups"), row: "heal" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.9, sensor: true },
    },
  },
});
