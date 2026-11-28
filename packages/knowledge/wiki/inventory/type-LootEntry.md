<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="type-LootEntry"></a>

### `LootEntry` (struct)

One line of a loot table.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `item` | `TableRow` | `0` | — | — | — | The row it gives. |
| `weight` | `number` | `0` | — | — | — | Its share of the draws; 0 is never drawn. |
| `min` | `number` | `0` | — | — | — | The fewest it gives when drawn. |
| `max` | `number` | `0` | — | — | — | The most it gives when drawn; under min gives min. |

```rust
/// One line of a loot table.
pub struct LootEntry {
    /// The row it gives.
    pub item: TableRow,
    /// Its share of the draws; 0 is never drawn.
    pub weight: f64,
    /// The fewest it gives when drawn.
    pub min: u32,
    /// The most it gives when drawn; under min gives min.
    pub max: u32,
}
```

<sub>Module `inventory` line 82</sub>
