<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="type-CraftDesc"></a>

### `CraftDesc` (struct)

What og.inventory.craft takes and gives.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `inputs` | `readonly ItemCount[]` | `[]` | — | — | — | What it takes from the container. |
| `outputs` | `readonly ItemCount[]` | `[]` | — | — | — | What it puts in the container once the inputs are taken. |

```rust
/// What og.inventory.craft takes and gives.
pub struct CraftDesc {
    /// What it takes from the container.
    pub inputs: List<ItemCount>,
    /// What it puts in the container once the inputs are taken.
    pub outputs: List<ItemCount>,
}
```

<sub>Module `inventory` line 102</sub>
