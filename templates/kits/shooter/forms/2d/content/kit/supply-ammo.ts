import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "supply-ammo",
    components: {
      "og.Sprite": { width: 0.6, height: 0.48, color: [0.96, 0.74, 0.18] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/pickups"), row: "ammo" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.95, sensor: true },
    },
  },
});
