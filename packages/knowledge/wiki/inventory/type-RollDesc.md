<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="type-RollDesc"></a>

### `RollDesc` (struct)

What og.inventory.roll draws.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entries` | `readonly LootEntry[]` | `[]` | — | — | — | The loot table's lines. |
| `rolls` | `number` | `0` | — | — | — | How many draws; 0 draws nothing. |

```rust
/// What og.inventory.roll draws.
pub struct RollDesc {
    /// The loot table's lines.
    pub entries: List<LootEntry>,
    /// How many draws; 0 draws nothing.
    pub rolls: u32,
}
```

<sub>Module `inventory` line 94</sub>
