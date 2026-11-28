<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PurchaseDesc"></a>

### `PurchaseDesc` (desc struct)

A purchase to ask the player for.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `product` | `string` | `""` | — | — | — | The product's id. |
| `quantity` | `number` | `1` | 1 … 99 | — | — | How many, for a consumable. |

```rust
/// A purchase to ask the player for.
#[og::desc]
pub struct PurchaseDesc {
    /// The product's id.
    pub product: String,
    /// How many, for a consumable.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(99)]
    pub quantity: u32,
}
```

<sub>Module `platform` line 387</sub>
