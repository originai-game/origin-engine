<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditShapeKind"></a>

### `EditShapeKind` (enum)

What an EditShape outlines.

A string: one of the variants below. The zero value is `"circle"`.

| Variant | Doc |
|---|---|
| `"circle"` | Within `radius` of `centre`. |
| `"polygon"` | Inside the polygon `points` (even-odd; at least three). |
| `"path"` | Within `width` / 2 of the polyline `points` (a road, a riverbank; at least two). |

```rust
/// What an EditShape outlines.
pub enum EditShapeKind {
    /// Within `radius` of `centre`.
    circle,
    /// Inside the polygon `points` (even-odd; at least three).
    polygon,
    /// Within `width` / 2 of the polyline `points` (a road, a riverbank; at least two).
    path,
}
```

<sub>Module `procgen` line 1475</sub>
