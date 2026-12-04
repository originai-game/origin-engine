import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "elixir",
    model: ref("base/kit/elixir-model"),
    components: {
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/items"), row: "elixir" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.95, sensor: true },
    },
  },
});
