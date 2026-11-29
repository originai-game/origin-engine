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
| `"needles"` | A conifer's tuft: four thin needles fanned in a cone round the leaf's stem, `width` the cone's half-width as a share of their length. |
| `"tuft"` | A conifer's needle cluster: two crossed UV-mapped cards for a branchlet's needle texture (one card at far levels). A `file.model` plant's tufts take a needle texture the cook draws; og.procgen.plant returns their cards only. |

```rust
/// Geometry built for each leaf.
pub enum PlantLeafShape {
    /// Six-vertex cupped pointed leaf blade (no texture required).
    blade,
    /// Single UV-mapped quad for a leaf alpha card.
    card,
    /// Two crossed UV-mapped quads.
    cross,
    /// A conifer's tuft: four thin needles fanned in a cone round the leaf's stem, `width` the cone's half-width as a share of their length.
    needles,
    /// A conifer's needle cluster: two crossed UV-mapped cards for a branchlet's needle texture (one card at far levels). A `file.model` plant's tufts take a needle texture the cook draws; og.procgen.plant returns their cards only.
    tuft,
}
```

<sub>Module `procgen` line 3203</sub>
