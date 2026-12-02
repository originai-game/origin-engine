import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "elixir",
    components: {
      "og.Sprite": { width: 0.56, height: 0.56, color: [1.0, 0.8, 0.24] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/items"), row: "elixir" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.9, sensor: true },
    },
  },
});
