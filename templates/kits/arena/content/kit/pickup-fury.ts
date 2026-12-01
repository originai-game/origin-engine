import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pickup-fury",
    model: ref("base/kit/pickup-fury-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/pickups"), row: "fury" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.9, sensor: true },
    },
  },
});
