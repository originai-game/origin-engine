<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularPick"></a>

### `ModularPick` (struct)

One piece a modular rule may draw.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | — | — | — | The piece's kind (the game's model index). |
| `weight` | `number` | `0` | ≥ 0 | — | — | Its share among the rule's pieces. |

```rust
/// One piece a modular rule may draw.
pub struct ModularPick {
    /// The piece's kind (the game's model index).
    pub kind: u32,
    /// Its share among the rule's pieces.
    #[og::min(0)]
    pub weight: f64,
}
```

<sub>Module `procgen` line 2672</sub>
