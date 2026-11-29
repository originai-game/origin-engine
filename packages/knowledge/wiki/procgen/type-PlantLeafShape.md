<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantLeafShape"></a>

### `PlantLeafShape` (enum)

Geometry built for each leaf.

A string: one of the variants below. The zero value is `"blade"`.

| Variant | Doc |
|---|---|
| `"blade"` | Six-vertex cupped pointed leaf blade (no texture required). |
| `"card"` | Single UV-mapped quad for a leaf alpha card. |
| `"cross"` | Two crossed UV-mapped quads. |

```rust
/// Geometry built for each leaf.
pub enum PlantLeafShape {
    /// Six-vertex cupped pointed leaf blade (no texture required).
    blade,
    /// Single UV-mapped quad for a leaf alpha card.
    card,
    /// Two crossed UV-mapped quads.
    cross,
}
```

<sub>Module `procgen` line 1005</sub>
