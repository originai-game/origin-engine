<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="type-ItemCount"></a>

### `ItemCount` (struct)

Some of one row.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `item` | `TableRow` | `0` | — | — | — | The row. |
| `count` | `number` | `0` | — | — | — | How many. |

```rust
/// Some of one row.
pub struct ItemCount {
    /// The row.
    pub item: TableRow,
    /// How many.
    pub count: u32,
}
```

<sub>Module `inventory` line 74</sub>
