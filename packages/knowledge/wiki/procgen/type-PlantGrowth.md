<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantGrowth"></a>

### `PlantGrowth` (enum)

Branching architecture of a procedural plant.

A string: one of the variants below. The zero value is `"deciduous"`.

| Variant | Doc |
|---|---|
| `"deciduous"` | Broadleaf branching: every branch continues into deeper child levels. |
| `"evergreen"` | Conifer branching: tapered stem with whorls shortening towards the apex. |

```rust
/// Branching architecture of a procedural plant.
pub enum PlantGrowth {
    /// Broadleaf branching: every branch continues into deeper child levels.
    deciduous,
    /// Conifer branching: tapered stem with whorls shortening towards the apex.
    evergreen,
}
```

<sub>Module `procgen` line 1256</sub>
