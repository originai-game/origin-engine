import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pickup-fury",
    components: {
      "og.Sprite": { width: 0.66, height: 0.66, color: [0.98, 0.56, 0.14] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/pickups"), row: "fury" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.9, sensor: true },
    },
  },
});
