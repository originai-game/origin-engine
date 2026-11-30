<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingRoofKind"></a>

### `BuildingRoofKind` (enum)

A roof kind. Every one but flat and shed is built over the footprint's straight skeleton, so any simple footprint (an L, T or U) takes it.

A string: one of the variants below. The zero value is `"flat"`.

| Variant | Doc |
|---|---|
| `"flat"` | Flat, with an optional parapet. |
| `"gable"` | Slopes from the long sides, a gable on each edge whose corners both turn convex and that is shorter than both neighbours. |
| `"hip"` | A slope from every edge. |
| `"gambrel"` | A gable roof that breaks `rise` above the eaves to the `upper` pitch. |
| `"mansard"` | A hip roof that breaks `rise` above the eaves to the `upper` pitch (0: flat on top). |
| `"shed"` | One slope rising from the front edge, a wall under it on every other edge. |

```rust
/// A roof kind. Every one but flat and shed is built over the footprint's straight skeleton, so any simple footprint (an L, T or U) takes it.
pub enum BuildingRoofKind {
    /// Flat, with an optional parapet.
    flat,
    /// Slopes from the long sides, a gable on each edge whose corners both turn convex and that is shorter than both neighbours.
    gable,
    /// A slope from every edge.
    hip,
    /// A gable roof that breaks `rise` above the eaves to the `upper` pitch.
    gambrel,
    /// A hip roof that breaks `rise` above the eaves to the `upper` pitch (0: flat on top).
    mansard,
    /// One slope rising from the front edge, a wall under it on every other edge.
    shed,
}
```

<sub>Module `procgen` line 2851</sub>
