<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceExclusionKind"></a>

### `PlaceExclusionKind` (enum)

What a PlaceExclusion keeps clear.

A string: one of the variants below. The zero value is `"mask"`.

| Variant | Doc |
|---|---|
| `"mask"` | Where the field `field` is at least `threshold` (a mask the game painted or computed). |
| `"circle"` | Within `size` metres of points[0]. |
| `"polygon"` | Inside the polygon `points` (even-odd; at least three). |
| `"path"` | Within size / 2 of the polyline `points` (a road, a river; at least two). |

```rust
/// What a PlaceExclusion keeps clear.
pub enum PlaceExclusionKind {
    /// Where the field `field` is at least `threshold` (a mask the game painted or computed).
    mask,
    /// Within `size` metres of points[0].
    circle,
    /// Inside the polygon `points` (even-odd; at least three).
    polygon,
    /// Within size / 2 of the polyline `points` (a road, a river; at least two).
    path,
}
```

<sub>Module `procgen` line 242</sub>
