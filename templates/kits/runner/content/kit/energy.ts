import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "energy",
    model: ref("base/kit/energy-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "energy" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.78, sensor: true },
    },
  },
});
