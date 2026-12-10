import { ref } from "@origingame/engine/author";

/** A relic lying in a cache cell: a lantern that is an og.Pickup of `count` of `row`, at (x, z) about the cell; the satchel takes what fits and leaves the rest lying. */
export function relicPickup(name: string, row: string, count: number, x: number, z: number) {
  return {
    name,
    model: ref("base/models/lantern"),
    components: {
      "og.Transform": { position: [x, 0.05, z] },
      "og.ItemStack": { item: { table: ref("base/tables/relics"), row }, count },
      "og.Pickup": { partial: true },
      "og.Collider": { shape: "sphere", radius: 1.1, offset: [0, 0.6, 0], sensor: true, layers: 4, mask: 2 },
    },
    children: [{ name: `${name}/glow`, components: { "og.Transform": { position: [0, 0.7, 0] }, "og.PointLight": { intensity: 5, distance: 7 } } }],
  } as const;
}
