<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-LineMode"></a>

### `LineMode` (enum)

How a line set's points join, as three.js's three line objects.

A string: one of the variants below. The zero value is `"strip"`.

| Variant | Doc |
|---|---|
| `"strip"` | One polyline through every point, as three.js Line. |
| `"segments"` | Pairs of points, each its own segment, as three.js LineSegments. |
| `"loop"` | A polyline closed back to its first point, as three.js LineLoop. |

```rust
/// How a line set's points join, as three.js's three line objects.
pub enum LineMode {
    /// One polyline through every point, as three.js Line.
    strip,
    /// Pairs of points, each its own segment, as three.js LineSegments.
    segments,
    /// A polyline closed back to its first point, as three.js LineLoop.
    r#loop,
}
```

<sub>Module `render` line 4452</sub>
