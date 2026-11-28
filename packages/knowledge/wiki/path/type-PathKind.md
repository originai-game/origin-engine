<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="type-PathKind"></a>

### `PathKind` (enum)

How the points make the curve.

A string: one of the variants below. The zero value is `"catmullRom"`.

| Variant | Doc |
|---|---|
| `"catmullRom"` | Through every point, as three.js CatmullRomCurve3: tension scales the tangents (0.5 is Catmull-Rom). |
| `"bezier"` | Cubic Bezier segments: anchor, two controls, anchor, ... (3n + 1 points open, 3n closed). |
| `"linear"` | Straight segments between the points. |

```rust
/// How the points make the curve.
pub enum PathKind {
    /// Through every point, as three.js CatmullRomCurve3: tension scales the tangents (0.5 is Catmull-Rom).
    catmullRom,
    /// Cubic Bezier segments: anchor, two controls, anchor, ... (3n + 1 points open, 3n closed).
    bezier,
    /// Straight segments between the points.
    linear,
}
```

<sub>Module `path` line 13</sub>
