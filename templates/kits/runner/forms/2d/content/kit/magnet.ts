import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "magnet",
    components: {
      "og.Sprite": { width: 0.56, height: 0.56, color: [0.86, 0.24, 0.74] },
      "og.Pickup": { partial: false },
      "og.ItemStack": { item: { table: ref("base/kit/tables/items"), row: "magnet" }, count: 1 },
      "og.Collider": { shape: "sphere", radius: 0.78, sensor: true },
    },
    children: [
      {
        name: "magnet-inner",
        components: {
          "og.Transform": { position: [0, 0.08, 0.02] },
          "og.Sprite": { width: 0.24, height: 0.36, color: [0.16, 0.18, 0.28] },
        },
      },
      {
        name: "magnet-pole-l",
        components: {
          "og.Transform": { position: [-0.18, 0.23, 0.03] },
          "og.Sprite": { width: 0.18, height: 0.12, color: [0.95, 0.97, 1.0] },
        },
      },
      {
        name: "magnet-pole-r",
        components: {
          "og.Transform": { position: [0.18, 0.23, 0.03] },
          "og.Sprite": { width: 0.18, height: 0.12, color: [0.95, 0.97, 1.0] },
        },
      },
    ],
  },
});
