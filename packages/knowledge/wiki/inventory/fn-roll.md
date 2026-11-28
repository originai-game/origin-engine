<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="fn-roll"></a>

### `og.inventory.roll`

Draw from a loot table on og.Rng: each draw picks an entry in proportion to its weight (og.Rng.weighted) and a count from min to max (og.Rng.integer). The same seed draws the same loot; nothing is added anywhere.

Also known as: loot table, drop table, random loot, gacha, chest loot, weighted drop

```ts
og.inventory.roll(world: World, desc: RollDesc): readonly ItemCount[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world; a system that calls this lists og.Rng in its writes. |
| `desc` | `RollDesc` | no | The entries and how many draws. |

**Returns** `readonly ItemCount[]`: One per draw that picked an entry, in draw order.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Draw from a loot table on og.Rng: each draw picks an entry in proportion to its weight (og.Rng.weighted) and a count from min to max (og.Rng.integer). The same seed draws the same loot; nothing is added anywhere.
#[og::aliases("loot table, drop table, random loot, gacha, chest loot, weighted drop")]
#[og::host(false)]
#[og::returns("One per draw that picked an entry, in draw order.")]
pub fn roll(
    /// The world; a system that calls this lists og.Rng in its writes.
    world: World,
    /// The entries and how many draws.
    desc: RollDesc,
) -> List<ItemCount> {
}
```

<sub>Module `inventory` line 243</sub>
