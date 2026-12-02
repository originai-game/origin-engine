import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "supply-medkit",
    model: ref("base/kit/supply-medkit-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/pickups"), row: "medkit" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.95, sensor: true },
    },
  },
});
