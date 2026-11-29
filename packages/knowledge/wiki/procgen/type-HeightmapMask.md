<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-HeightmapMask"></a>

### `HeightmapMask` (enum)

Macro shaping mask applied to generated terrain heights.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | No mask (raw domain-warped FBM). |
| `"island"` | Radial coastal falloff pushing edges down to sea level. |
| `"ridge"` | Ridged mountain shaping blending sharp crests into the base FBM. |

```rust
/// Macro shaping mask applied to generated terrain heights.
pub enum HeightmapMask {
    /// No mask (raw domain-warped FBM).
    none,
    /// Radial coastal falloff pushing edges down to sea level.
    island,
    /// Ridged mountain shaping blending sharp crests into the base FBM.
    ridge,
}
```

<sub>Module `procgen` line 826</sub>
